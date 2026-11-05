// La moitié client d'Ultimine : la touche, la molette, l'état envoyé au serveur. Injecté comme
// `crate::game::ultimine_client`. Ne fait rien sur le `Game` d'un serveur.
use super::Game;
use super::ultimine::{self as engine, ClientState, Dir, Shape};
use std::sync::Mutex;

/// Tant que le joueur est actif, l'état repart à cet intervalle : le serveur le considère
/// inactif après 2 secondes de silence (spec §3.4).
const HEARTBEAT_TICKS: u32 = 10;

struct Client {
    key_down: bool,
    /// Conservée jusqu'à la fermeture du jeu.
    shape: Shape,
    /// La dernière face visée.
    face: Dir,
    last_sent: Option<ClientState>,
    ticks_since_sent: u32,
    /// Les limites du serveur (`max_blocks`, `max_depth`). `None` tant qu'il n'a pas répondu.
    ready: Option<(u32, u32)>,
    told_ready: bool,
}

static CLIENT: Mutex<Client> = Mutex::new(Client {
    key_down: false,
    shape: Shape::Free,
    face: Dir::Up,
    last_sent: None,
    ticks_since_sent: 0,
    ready: None,
    told_ready: false,
});

fn client<T>(run: impl FnOnce(&mut Client) -> T) -> T {
    let mut client = CLIENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run(&mut client)
}

impl Game<'_> {
    /// Le mod est allumé, la touche enfoncée et le joueur en jeu, sans écran ouvert.
    fn ultimine_active(&self) -> bool {
        self.native_window()
            && self.native_on(engine::ID)
            && self.native_playing()
            && client(|c| c.key_down)
    }

    pub(super) fn ultimine_key(&mut self, key: &str, pressed: bool) {
        if !self.native_window() {
            return;
        }
        if key == self.native_mod_key(engine::ID, engine::KEY, engine::DEFAULT_KEY) {
            client(|c| c.key_down = pressed);
        }
    }

    pub(super) fn ultimine_wheel(&mut self, steps: f32, claimed: &mut bool) {
        if steps == 0.0 || !self.ultimine_active() {
            return;
        }
        client(|c| {
            c.shape = if steps > 0.0 {
                c.shape.prev()
            } else {
                c.shape.next()
            };
        });
        *claimed = true;
        self.ultimine_send_state();
    }

    pub(super) fn ultimine_client_tick(&mut self) {
        if self.native_window() {
            self.ultimine_send_state();
        }
    }

    pub(super) fn ultimine_from_server(&mut self, channel: &str, data: &[u8]) {
        if channel != engine::CHANNEL_READY {
            return;
        }
        let Some((max_blocks, max_depth)) = engine::decode_ready(data) else {
            return;
        };
        client(|c| {
            if max_blocks == 0 {
                c.ready = None;
                return;
            }
            c.ready = Some((max_blocks, max_depth));
            if !c.told_ready {
                c.told_ready = true;
                log::info!("ultimine: serveur prêt (max_blocks={max_blocks}, max_depth={max_depth})");
            }
        });
    }

    pub(super) fn ultimine_level_unload(&mut self) {
        if self.native_window() {
            client(|c| {
                c.ready = None;
                c.last_sent = None;
            });
        }
    }

    /// La face visée et le regard. Sans bloc visé, la face reste la dernière connue.
    fn ultimine_aim(&mut self) -> (Dir, Dir) {
        let facing = Dir::from_yaw(self.yaw);
        let aimed = self.ultimine_hit().and_then(|hit| Dir::from_normal(hit.face));
        let face = client(|c| {
            if let Some(face) = aimed {
                c.face = face;
            }
            c.face
        });
        (face, facing)
    }

    fn ultimine_hit(&self) -> Option<super::Hit> {
        let eye = self.eye_position()?;
        let dir = super::view_vector(self.yaw, self.pitch);
        self.clip_ray(eye, dir, self.block_reach)
    }

    /// Envoie l'état s'il a changé, et régulièrement tant que le joueur est actif. Un envoi qui
    /// échoue (pas encore connecté, serveur sans le mod) sera retenté au prochain tick.
    fn ultimine_send_state(&mut self) {
        let active = self.ultimine_active();
        let (face, facing) = self.ultimine_aim();
        let shape = client(|c| c.shape);
        let state = ClientState {
            active,
            shape,
            face,
            facing,
        };
        let due = client(|c| {
            c.ticks_since_sent = c.ticks_since_sent.saturating_add(1);
            match c.last_sent {
                None => active,
                Some(last) => last != state || (active && c.ticks_since_sent >= HEARTBEAT_TICKS),
            }
        });
        if due
            && self
                .native_net_send_to_server(engine::CHANNEL_STATE, &state.encode())
                .is_ok()
        {
            client(|c| {
                c.last_sent = Some(state);
                c.ticks_since_sent = 0;
            });
        }
    }
}
