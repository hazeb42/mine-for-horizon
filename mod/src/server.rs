// La moitié serveur de Mine for Horizon : l'état de chaque joueur, la configuration, la casse des blocs
// supplémentaires et leur butin regroupé au bloc visé (spec §3.4).

use crate::engine::{self, BlockView, ClientState, Config, Msg, Pos, Request};
use crate::net::{self, StateMsg};
use crate::view::{self, HostView};
use mod_api::{BlockDropsEvent, ConfigPath, IPayloadContext, ItemStack, PlayerRef, ServerHost, Text};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Sans message depuis ce nombre de ticks du serveur (2 s), le joueur compte comme inactif (touche
/// perdue, déconnexion). Compté en ticks et pas avec `std::time` : l'horloge n'existe pas dans un mod
/// wasm, où `Instant::now()` arrête le mod.
const STALE: u64 = 40;

/// Les ticks du serveur depuis le chargement du mod, comptés par `on_tick`.
static TICKS: AtomicU64 = AtomicU64::new(0);

/// La fin d'un tick du serveur (le point d'accroche `server_tick`).
pub fn on_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

/// Le dernier message reçu au tick `at` est-il encore valable ?
fn fresh(at: u64) -> bool {
    TICKS.load(Ordering::Relaxed).saturating_sub(at) < STALE
}

#[derive(Default)]
struct Server {
    /// L'état de chaque joueur et le tick de son dernier message.
    players: HashMap<u128, (ClientState, u64)>,
    /// La configuration lue, `None` tant que rien ne l'a demandée.
    config: Option<Result<Config, Msg>>,
    /// Le fichier tel qu'il était à la dernière lecture.
    read: Option<Vec<u8>>,
    /// Le mod casse des blocs supplémentaires : ses cassages repassent par `break_block`.
    breaking: bool,
    /// Le butin des blocs supplémentaires, tant qu'il doit apparaître au bloc visé.
    gather: Option<Gather>,
}

struct Gather {
    player: u128,
    origin: Pos,
    blocks: Vec<Pos>,
    stacks: Vec<ItemStack>,
    experience: u32,
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);

fn server<T>(run: impl FnOnce(&mut Server) -> T) -> T {
    let mut guard = SERVER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run(guard.get_or_insert_with(Server::default))
}

/// `mine_for_horizon:state` : l'état d'un joueur. Quand il devient actif, le serveur relit sa configuration
/// et lui répond avec ses limites.
pub fn on_state(msg: StateMsg, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    let uuid = player.uuid();
    let state = msg.decode();
    let now_active = state.is_some_and(|s| s.active);
    let was_active = server(|s| {
        let was = s
            .players
            .get(&uuid)
            .is_some_and(|(old, at)| old.active && fresh(*at));
        match state {
            Some(state) => {
                s.players.insert(uuid, (state, TICKS.load(Ordering::Relaxed)));
            }
            None => {
                s.players.remove(&uuid);
            }
        }
        was
    });
    if now_active && !was_active {
        reload_config(host);
        let config = server(|s| s.config.clone());
        if let Some(Err(reason)) = &config {
            let _ = player.tell(host, disabled(reason));
        }
        net::send_ready(host, player, config.and_then(Result::ok).as_ref());
    }
    Ok(())
}

/// « Mine for Horizon désactivé : <raison> (<fichier>) », dans la langue du joueur qui le lit.
fn disabled(reason: &Msg) -> Text {
    Text::translate(
        engine::KEY_DISABLED,
        vec![crate::text_of(reason), Text::literal(engine::CONFIG_FILE)],
    )
}

/// Relit `config/mine_for_horizon.json` s'il a changé, et le crée s'il manque. Une erreur désactive le mod
/// et s'écrit dans le log.
fn reload_config(host: &dyn ServerHost) {
    let files = host.config_files();
    let Ok(path) = ConfigPath::new(engine::CONFIG_PATH) else {
        return;
    };
    let bytes = match files.read(&path) {
        Ok(bytes) => bytes,
        Err(_) => {
            if let Err(e) = files.write(&path, engine::DEFAULT_CONFIG_JSON.as_bytes()) {
                diag!("impossible d'écrire {}: {e:?}", engine::CONFIG_FILE);
            }
            engine::DEFAULT_CONFIG_JSON.as_bytes().to_vec()
        }
    };
    if server(|s| s.config.is_some() && s.read.as_ref() == Some(&bytes)) {
        return;
    }
    let parsed = std::str::from_utf8(&bytes)
        .map_err(engine::unreadable)
        .and_then(Config::from_json);
    if let Err(reason) = &parsed {
        // Le serveur n'a pas de langue : le log donne la clé et ses arguments.
        diag!("désactivé : {reason:?}");
    }
    server(|s| {
        s.config = Some(parsed);
        s.read = Some(bytes);
    });
}

fn current_config() -> Option<Config> {
    server(|s| s.config.clone().and_then(Result::ok))
}

/// L'état du joueur, `None` s'il est inactif ou si son dernier message est trop ancien.
fn player_state(uuid: u128) -> Option<ClientState> {
    server(|s| {
        s.players
            .get(&uuid)
            .filter(|(state, at)| state.active && fresh(*at))
            .map(|(state, _)| *state)
    })
}

/// Casse les blocs supplémentaires. Le jeu casse ensuite le bloc visé.
pub fn on_break(host: &mut dyn ServerHost, origin: Pos) {
    if server(|s| s.breaking) {
        return;
    }
    let Some(player) = host.players().acting_player() else {
        return;
    };
    let uuid = player.uuid();
    let Some(state) = player_state(uuid) else {
        return;
    };
    if server(|s| s.config.is_none()) {
        reload_config(host);
    }
    let Some(config) = current_config() else {
        return;
    };
    let Some(feet) = player.entity().position(&*host) else {
        return;
    };
    let request = Request {
        origin,
        face: state.face,
        facing: state.facing,
        feet_y: feet[1].floor() as i32,
        shape: state.shape,
    };
    let blocks = match HostView::of_player(&*host, player, true) {
        Some(view) => engine::plan(&view, &request, &config),
        None => return,
    };
    if blocks.len() <= 1 {
        return;
    }
    let creative = player.is_creative(&*host).unwrap_or(false);
    server(|s| {
        s.breaking = true;
        s.gather = config.gather_drops.then(|| Gather {
            player: uuid,
            origin,
            blocks: blocks[1..].to_vec(),
            stacks: Vec::new(),
            experience: 0,
        });
    });
    for &block in &blocks[1..] {
        if !break_extra(host, player, block, &config, creative) {
            break;
        }
    }
    let gathered = server(|s| {
        s.breaking = false;
        s.gather.take()
    });
    if let Some(gather) = gathered {
        set_down(host, player, gather);
    }
}

/// Un bloc supplémentaire. `false` pour arrêter là.
fn break_extra(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    block: Pos,
    config: &Config,
    creative: bool,
) -> bool {
    // Il a pu tomber ou disparaître depuis le calcul.
    let still = HostView::of_player(&*host, player, true)
        .is_some_and(|view| view.block(block).is_some_and(|b| b.selectable));
    if !still {
        return true;
    }
    if config.protect_tool && !creative && view::tool_must_stop(&*host, player) {
        return false;
    }
    if player.destroy_block(host, block, false) && !creative {
        player.add_exhaustion(host, engine::extra_fatigue(config));
    }
    true
}

/// `block_drops` : garde le butin et l'XP d'un bloc supplémentaire de ce joueur.
pub fn on_drops(event: &mut BlockDropsEvent<'_>) {
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    server(|s| {
        let Some(gather) = s.gather.as_mut().filter(|_| s.breaking) else {
            return;
        };
        if event.breaker != Some(gather.player) || !gather.blocks.contains(&pos) {
            return;
        }
        gather
            .stacks
            .extend(event.drops.drain(..).map(|drop| drop.stack));
        gather.experience += std::mem::take(&mut event.experience);
    });
}

/// Pose au bloc visé le butin et l'XP gardés.
fn set_down(host: &mut dyn ServerHost, player: PlayerRef, gather: Gather) {
    let Some(level) = player.level(&*host) else {
        return;
    };
    for stack in gather.stacks {
        if let Err(e) = level.pop_resource(host, gather.origin, stack) {
            diag!("butin non posé : {e:?}");
        }
    }
    if gather.experience > 0 {
        let [x, y, z] = gather.origin.map(|v| f64::from(v) + 0.5);
        level.award_experience(host, x, y, z, gather.experience);
    }
}
