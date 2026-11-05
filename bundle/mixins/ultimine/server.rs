// La moitié serveur d'Ultimine. Injecté comme `crate::game::ultimine_server`. Elle ne fait rien
// sur un `Game` connecté à un serveur distant, dont la fenêtre du jeu en solo.
use super::Game;
use super::ultimine::{self as engine, BlockView, ClientState, Config, Pos, Request};
use super::ultimine_view::GameView;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

/// Sans message depuis ce délai, le joueur compte comme inactif (touche perdue, déconnexion).
const STALE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Server {
    players: HashMap<u128, (ClientState, Instant)>,
    /// La configuration lue, `None` tant que rien ne l'a demandée.
    config: Option<Result<Config, String>>,
    modified: Option<SystemTime>,
    /// Le mod casse des blocs supplémentaires : ses cassages repassent par `native_destroy_block`.
    breaking: bool,
    /// Le bloc visé, tant que le butin et l'XP doivent y apparaître.
    gather: Option<Pos>,
}

thread_local! {
    static SERVER: RefCell<Server> = RefCell::default();
}

fn server<T>(run: impl FnOnce(&mut Server) -> T) -> T {
    SERVER.with(|s| run(&mut s.borrow_mut()))
}

/// Relit `config/ultimine.json` si sa date a changé et le crée s'il manque. Une erreur désactive
/// le mod et s'écrit dans le log.
fn reload_config() {
    let Ok(dir) = Game::native_config_dir() else {
        return;
    };
    let path = dir.join(engine::CONFIG_FILE);
    let modified = match std::fs::metadata(&path) {
        Ok(meta) => meta.modified().ok(),
        Err(_) => {
            if let Err(e) = std::fs::write(&path, engine::DEFAULT_CONFIG_JSON) {
                log::warn!("ultimine: impossible d'écrire {}: {e}", path.display());
            }
            std::fs::metadata(&path).ok().and_then(|m| m.modified().ok())
        }
    };
    let unchanged = server(|s| s.config.is_some() && s.modified == modified);
    if unchanged {
        return;
    }
    let parsed = std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| Config::from_json(&text));
    if let Err(e) = &parsed {
        log::warn!("ultimine désactivé : {e}");
    }
    server(|s| {
        s.config = Some(parsed);
        s.modified = modified;
    });
}

impl Game<'_> {
    pub(super) fn ultimine_from_client(&mut self, player: u128, channel: &str, data: &[u8]) {
        if self.remote.is_some() || channel != engine::CHANNEL_STATE {
            return;
        }
        let state = ClientState::decode(data);
        let now_active = state.is_some_and(|s| s.active);
        let was_active = server(|s| {
            let was = s.players.get(&player).is_some_and(|(old, at)| old.active && at.elapsed() < STALE);
            match state {
                Some(state) => {
                    s.players.insert(player, (state, Instant::now()));
                }
                None => {
                    s.players.remove(&player);
                }
            }
            was
        });
        if now_active && !was_active {
            reload_config();
            let reply = engine::encode_ready(self.ultimine_config().as_ref());
            if let Err(e) = self.native_net_send_to_player(player, engine::CHANNEL_READY, &reply) {
                log::warn!("ultimine: réponse non envoyée : {e}");
            }
        }
    }

    /// Casse les blocs supplémentaires (spec §3.4). Le jeu casse ensuite le bloc visé.
    pub(super) fn ultimine_on_destroy(&mut self, pos: [i32; 3]) {
        if self.remote.is_some() || server(|s| s.breaking) {
            return;
        }
        let Some(player) = self.native_acting_player() else {
            return;
        };
        let Some(state) = Self::ultimine_player_state(player.uuid) else {
            return;
        };
        let Some(config) = self.ultimine_config() else {
            return;
        };
        let request = Request {
            origin: pos,
            face: state.face,
            facing: state.facing,
            feet_y: player.position[1].floor() as i32,
            shape: state.shape,
        };
        let blocks = engine::plan(&GameView { game: &*self }, &request, &config);
        server(|s| {
            s.breaking = true;
            s.gather = config.gather_drops.then_some(pos);
        });
        for &block in blocks.iter().skip(1) {
            if !self.ultimine_break_extra(block, &config) {
                break;
            }
        }
        server(|s| {
            s.breaking = false;
            s.gather = None;
        });
    }

    /// Un bloc supplémentaire. `false` pour arrêter là.
    fn ultimine_break_extra(&mut self, block: Pos, config: &Config) -> bool {
        // Il a pu tomber ou disparaître depuis le calcul.
        let view = GameView { game: &*self };
        if !view.block(block).is_some_and(|b| b.selectable) {
            return true;
        }
        if config.protect_tool && !self.creative && self.ultimine_tool_must_stop() {
            return false;
        }
        let [x, y, z] = block;
        let before = self.world.block(x, y, z);
        if let Err(e) = self.break_block_as_player(block) {
            log::warn!("ultimine: cassage de {block:?} refusé : {e}");
            return false;
        }
        if !self.creative && self.world.block(x, y, z) != before {
            let extra = engine::extra_fatigue(config);
            if let Some(player) = self.player.as_mut() {
                player.cause_food_exhaustion(extra);
            }
        }
        true
    }

    fn ultimine_tool_must_stop(&self) -> bool {
        let Some(stack) = self.held() else {
            return false;
        };
        let Some(item) = self.res.items().get(&stack.item) else {
            return false;
        };
        let per_block = item.tool_damage_per_block.unwrap_or(0);
        engine::tool_must_stop(item.max_damage, stack.damage, per_block)
    }

    /// Fait apparaître au bloc visé le butin d'un bloc supplémentaire. `false` pour laisser faire
    /// le jeu.
    pub(super) fn ultimine_pop(
        &mut self,
        pos: [i32; 3],
        stack: &horizon_client::items::ItemStack,
    ) -> bool {
        let Some(origin) = server(|s| s.gather) else {
            return false;
        };
        if origin == pos {
            return false;
        }
        server(|s| s.gather = None);
        self.pop_resource(origin, stack.clone());
        server(|s| s.gather = Some(origin));
        true
    }

    /// Pareil pour l'XP.
    pub(super) fn ultimine_orbs(&mut self, at: [f64; 3], value: u32) -> bool {
        let Some(origin) = server(|s| s.gather) else {
            return false;
        };
        let target = origin.map(|v| f64::from(v) + 0.5);
        if at == target {
            return false;
        }
        server(|s| s.gather = None);
        self.spawn_orbs(target, value);
        server(|s| s.gather = Some(origin));
        true
    }

    /// L'état du joueur, `None` s'il est inactif ou si son dernier message est trop ancien.
    pub(super) fn ultimine_player_state(player: u128) -> Option<ClientState> {
        server(|s| {
            s.players
                .get(&player)
                .filter(|(state, at)| state.active && at.elapsed() < STALE)
                .map(|(state, _)| *state)
        })
    }

    /// La configuration, `None` si elle est invalide.
    pub(super) fn ultimine_config(&self) -> Option<Config> {
        if server(|s| s.config.is_none()) {
            reload_config();
        }
        server(|s| s.config.clone().and_then(Result::ok))
    }
}
