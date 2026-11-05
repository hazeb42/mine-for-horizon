// La moitié client d'Ultimine : la touche, la molette, l'état envoyé au serveur. Injecté comme
// `crate::game::ultimine_client`. Ne fait rien sur le `Game` d'un serveur.
use super::Game;
use super::ultimine::{self as engine, BlockView, ClientState, Config, Dir, Pos, Request, Shape, Wheel};
use super::ultimine_view::GameView;
use std::sync::Mutex;

/// Tant que le joueur est actif, l'état repart à cet intervalle : le serveur le considère
/// inactif après 2 secondes de silence (spec §3.4).
const HEARTBEAT_TICKS: u32 = 10;

struct Client {
    /// Conservée jusqu'à la fermeture du jeu.
    shape: Shape,
    wheel: Wheel,
    /// La dernière face visée.
    face: Dir,
    last_sent: Option<ClientState>,
    ticks_since_sent: u32,
    /// Les limites du serveur (`max_blocks`, `max_depth`). `None` tant qu'il n'a pas répondu.
    ready: Option<(u32, u32)>,
    told_ready: bool,
    /// Le dernier calcul : les blocs, s'ils sont valides, et rien tant que le mod est inactif.
    plan: Option<Vec<Pos>>,
    /// Le texte à afficher, `None` tant que le mod est inactif ou sans réponse du serveur.
    label: Option<String>,
}

static CLIENT: Mutex<Client> = Mutex::new(Client {
    shape: Shape::Free,
    wheel: Wheel::new(),
    face: Dir::Up,
    last_sent: None,
    ticks_since_sent: 0,
    ready: None,
    told_ready: false,
    plan: None,
    label: None,
});

/// Les contours à dessiner. Le rendu tourne sur un autre fil et dans un autre crate.
fn publish_outline(blocks: &[Pos]) {
    use horizon_client_render::gfx::native_render::ultimine_preview as preview;
    preview::publish(
        engine::silhouette(blocks)
            .into_iter()
            .map(|engine::Edge(a, b)| (a, b))
            .collect(),
    );
}

/// Le dernier calcul du client, `None` si le mod est inactif ou si le bloc visé n'est pas valide.
pub(super) fn ultimine_client_plan() -> Option<Vec<Pos>> {
    client(|c| c.plan.clone())
}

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
            && self.ultimine_key_held()
    }

    /// La touche telle qu'elle est maintenant. `native_key` ne suffit pas : le chat, d'autres
    /// écrans et une perte de focus avalent le relâchement, et le mod resterait actif.
    fn ultimine_key_held(&self) -> bool {
        let name = self.native_mod_key(engine::ID, engine::KEY, engine::DEFAULT_KEY);
        if let Some(key) = horizon_client::keybinds::key_code(&name) {
            return self.physical_keys.contains(&key);
        }
        horizon_client::keybinds::mouse_button(&name)
            .is_some_and(|button| self.physical_buttons.contains(&button))
    }

    pub(super) fn ultimine_wheel(&mut self, steps: f32, claimed: &mut bool) {
        if steps == 0.0 || !self.ultimine_active() {
            return;
        }
        *claimed = true;
        let whole = client(|c| {
            let whole = c.wheel.push(steps);
            for _ in 0..whole.abs() {
                c.shape = if whole > 0 {
                    c.shape.prev()
                } else {
                    c.shape.next()
                };
            }
            whole
        });
        if whole != 0 {
            self.ultimine_send_state();
        }
    }

    pub(super) fn ultimine_client_tick(&mut self) {
        if self.native_window() {
            self.ultimine_send_state();
            self.ultimine_update_plan();
        }
    }

    /// Calcule ce qu'un minage casserait maintenant, avec les limites du serveur.
    fn ultimine_update_plan(&mut self) {
        let ready = client(|c| c.ready);
        let Some((max_blocks, max_depth)) = ready.filter(|_| self.ultimine_active()) else {
            publish_outline(&[]);
            client(|c| {
                c.plan = None;
                c.label = None;
            });
            return;
        };
        let shape = client(|c| c.shape);
        let config = Config {
            max_blocks,
            max_depth,
            ..Config::default()
        };
        let (face, facing) = self.ultimine_aim();
        let feet_y = self.player.as_ref().map(|p| p.position.y.floor() as i32);
        let view = GameView { game: &*self };
        let plan = self
            .ultimine_hit()
            .zip(feet_y)
            .filter(|(hit, _)| view.block(hit.pos).is_some_and(|b| b.selectable))
            .map(|(hit, feet_y)| {
                let request = Request {
                    origin: hit.pos,
                    face,
                    facing,
                    feet_y,
                    shape,
                };
                engine::plan(&view, &request, &config)
            });
        let label = engine::blocks_label(shape, plan.as_ref().map(Vec::len));
        publish_outline(plan.as_deref().unwrap_or_default());
        client(|c| {
            c.plan = plan;
            c.label = Some(label);
        });
    }

    /// Le texte, centré sous le viseur.
    pub(super) fn ultimine_hud(&mut self, batch: &mut horizon_client::hud::HudBatch) {
        let Some(label) = client(|c| c.label.clone()) else {
            return;
        };
        let (width, height) = self.gui_size();
        let x = (width - self.native_text_width(&label)) / 2.0;
        self.native_text(batch, &label, [x, height / 2.0 + 12.0], 0x00FF_FFFF, true);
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
                c.plan = None;
                c.label = None;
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
                c.plan = None;
                c.label = None;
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
