// La moitié serveur d'Ultimine. Injecté comme `crate::game::ultimine_server`. Elle ne fait rien
// sur un `Game` connecté à un serveur distant, dont la fenêtre du jeu en solo.
use super::Game;
use super::ultimine::{self as engine, ClientState, Config};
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
