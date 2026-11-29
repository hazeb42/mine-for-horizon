// Les deux messages de Mine for Horizon. Le client dit au serveur s'il est actif, avec sa forme et son
// regard (`mine_for_horizon:state`) ; le serveur répond avec ses limites (`mine_for_horizon:ready`). Les deux sont
// optionnels : sur un serveur sans le mod, la connexion marche et le mod ne fait rien.

use crate::engine::{self, ClientState};
use crate::{client, server};
use mod_api::{ClientHost, PayloadCodec, PayloadId, Registrar, ServerHost, ToClient, ToServer};
use std::sync::Mutex;

/// `ClientState`, octet par octet comme `ClientState::encode` : le serveur le vérifie avec
/// `ClientState::decode`.
#[derive(PayloadCodec)]
pub struct StateMsg {
    pub active: u8,
    pub shape: u8,
    pub face: u8,
    pub facing: u8,
}

impl StateMsg {
    pub fn of(state: &ClientState) -> StateMsg {
        let [active, shape, face, facing] = state.encode();
        StateMsg {
            active,
            shape,
            face,
            facing,
        }
    }

    pub fn decode(&self) -> Option<ClientState> {
        ClientState::decode(&[self.active, self.shape, self.face, self.facing])
    }
}

/// Les limites du serveur. `max_blocks = 0` : sa configuration est invalide.
#[derive(PayloadCodec)]
pub struct ReadyMsg {
    pub max_blocks: i32,
    pub max_depth: i32,
}

// Les jetons de la dernière inscription : un rechargement du mod en donne de nouveaux.
static STATE: Mutex<Option<ToServer<StateMsg>>> = Mutex::new(None);
static READY: Mutex<Option<ToClient<ReadyMsg>>> = Mutex::new(None);

pub fn register(r: &mut dyn Registrar) {
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar(engine::PROTOCOL).optional();
    let state = view.play_to_server_typed::<StateMsg>(
        PayloadId(engine::CHANNEL_STATE.into()),
        server::on_state,
    );
    let ready = view.play_to_client_typed::<ReadyMsg>(
        PayloadId(engine::CHANNEL_READY.into()),
        client::on_ready,
    );
    *lock(&STATE) = Some(state);
    *lock(&READY) = Some(ready);
}

/// Envoie l'état au serveur. `false` s'il n'est pas parti (pas encore connecté, serveur sans le mod).
pub fn send_state(host: &mut dyn ClientHost, state: &ClientState) -> bool {
    let token = lock(&STATE);
    token
        .as_ref()
        .is_some_and(|t| t.send(host, &StateMsg::of(state)).is_ok())
}

/// Répond à un joueur avec les limites du serveur.
pub fn send_ready(
    host: &mut dyn ServerHost,
    player: mod_api::PlayerRef,
    config: Option<&engine::Config>,
) {
    let (max_blocks, max_depth) = config.map_or((0, 0), |c| (c.max_blocks, c.max_depth));
    let msg = ReadyMsg {
        max_blocks: max_blocks as i32,
        max_depth: max_depth as i32,
    };
    let token = lock(&READY);
    if let Some(token) = token.as_ref()
        && let Err(e) = token.send(host, player, &msg)
    {
        diag!("réponse non envoyée : {e:?}");
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
