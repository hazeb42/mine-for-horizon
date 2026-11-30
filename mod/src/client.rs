// La moitié client de Mine for Horizon : la touche, la molette, l'état envoyé au serveur, le texte sous le
// viseur et les contours des blocs concernés.

use crate::engine::{self, ClientState, Config, Dir, Edge, Msg, Pos, Request, Shape, Wheel};
use crate::net::{self, ReadyMsg};
use crate::view::HostView;
use mod_api::{
    ClientHost, CrosshairTarget, DrawContext, Flow, Hand, IPayloadContext, KeyRegistration,
    Registrar, WorldDepth, WorldDrawContext, WorldLine,
};
use std::sync::Mutex;

/// Tant que le joueur est actif, l'état repart à cet intervalle : le serveur le considère inactif
/// après 2 secondes de silence (spec §3.4).
const HEARTBEAT_TICKS: u32 = 10;
const OUTLINE_COLOR: u32 = 0xE6FF_FFFF;
const OUTLINE_WIDTH: f32 = 2.0;
const LABEL_COLOR: u32 = 0xFFFF_FFFF;

struct Client {
    /// Conservée jusqu'à la fermeture du jeu.
    shape: Shape,
    wheel: Wheel,
    /// La dernière face visée.
    face: Dir,
    /// La touche enfoncée au dernier tick, en jeu.
    active: bool,
    last_sent: Option<ClientState>,
    ticks_since_sent: u32,
    /// Les limites du serveur (`max_blocks`, `max_depth`). `None` tant qu'il n'a pas répondu.
    ready: Option<(u32, u32)>,
    told_ready: bool,
    /// Les arêtes à dessiner, vides tant que le mod est inactif.
    edges: Vec<Edge>,
    /// Le texte à afficher, `None` tant que le mod est inactif ou sans réponse du serveur.
    label: Option<String>,
}

static CLIENT: Mutex<Client> = Mutex::new(Client {
    shape: Shape::Free,
    wheel: Wheel::new(),
    face: Dir::Up,
    active: false,
    last_sent: None,
    ticks_since_sent: 0,
    ready: None,
    told_ready: false,
    edges: Vec::new(),
    label: None,
});

fn client<T>(run: impl FnOnce(&mut Client) -> T) -> T {
    let mut guard = CLIENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run(&mut guard)
}

/// La touche, sous le nom du mod dans Options > Commandes.
pub fn register_key(r: &mut dyn Registrar) {
    r.register_key_mapping(
        KeyRegistration::new(engine::KEY, engine::DEFAULT_KEY)
            .label("key.mine_for_horizon.activate")
            .category("key.categories.mine_for_horizon"),
    );
}

/// Le joueur est en jeu, sans écran ouvert, la touche enfoncée, et il ne tient pas de baguette de
/// Wands for Horizon : les deux mods se partagent la touche, et la baguette l'emporte (sa molette change
/// son mode). La molette et le minage restent alors ceux du jeu et de la baguette.
fn key_active(host: &dyn ClientHost) -> bool {
    host.playing() && host.is_down(engine::ID, engine::KEY) && !holds_wand(host)
}

/// Le joueur local tient en main principale un objet de Wands for Horizon.
fn holds_wand(host: &dyn ClientHost) -> bool {
    host.local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Main))
        .is_some_and(|stack| engine::wand_in_hand(&stack.item().id(host)))
}

pub fn tick(host: &mut dyn ClientHost) {
    let active = key_active(&*host);
    client(|c| c.active = active);
    send_state(host, active);
    update_plan(&*host, active);
}

/// La molette, touche enfoncée : change de forme et ne fait pas défiler la barre d'objets.
pub fn wheel(host: &mut dyn ClientHost, steps: f64) -> Flow {
    if steps == 0.0 || !client(|c| c.active) || !key_active(&*host) {
        return Flow::Continue;
    }
    let whole = client(|c| {
        let whole = c.wheel.push(steps as f32);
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
        send_state(host, true);
    }
    Flow::Cancel
}

/// La face visée et le regard. Sans bloc visé, la face reste la dernière connue.
fn aim(host: &dyn ClientHost) -> (Option<Pos>, Dir, Dir) {
    let (origin, aimed) = match host.crosshair_target() {
        Some(CrosshairTarget::Block { pos, hit, .. }) => {
            (Some([pos.x, pos.y, pos.z]), Dir::from_normal(hit.face))
        }
        _ => (None, None),
    };
    let yaw = host
        .local_player()
        .and_then(|p| p.entity().rotation(host))
        .map_or(0.0, |[yaw, _]| yaw);
    let face = client(|c| {
        if let Some(face) = aimed {
            c.face = face;
        }
        c.face
    });
    (origin, face, Dir::from_yaw(yaw))
}

/// Envoie l'état s'il a changé, et régulièrement tant que le joueur est actif. Un envoi qui
/// échoue (pas encore connecté, serveur sans le mod) sera retenté au prochain tick.
fn send_state(host: &mut dyn ClientHost, active: bool) {
    let (_, face, facing) = aim(&*host);
    let state = ClientState {
        active,
        shape: client(|c| c.shape),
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
    if due && net::send_state(host, &state) {
        client(|c| {
            c.last_sent = Some(state);
            c.ticks_since_sent = 0;
        });
    }
}

/// Calcule ce qu'un minage casserait maintenant, avec les limites du serveur.
fn update_plan(host: &dyn ClientHost, active: bool) {
    let ready = client(|c| c.ready).filter(|_| active);
    let player = host.local_player();
    let Some(((max_blocks, max_depth), player)) = ready.zip(player) else {
        client(|c| {
            c.edges.clear();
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
    let (origin, face, facing) = aim(host);
    let feet_y = player
        .entity()
        .position(host)
        .map(|p| p[1].floor() as i32);
    let plan = HostView::of_player(host, player, false).and_then(|view| {
        let origin = origin?;
        let feet_y = feet_y?;
        use engine::BlockView;
        view.block(origin).filter(|b| b.selectable)?;
        let request = Request {
            origin,
            face,
            facing,
            feet_y,
            shape,
        };
        Some(engine::plan(&view, &request, &config))
    });
    // Refait à chaque tick : un changement de langue se voit tout de suite.
    let label = say(host, &engine::blocks_label(shape, plan.as_ref().map(Vec::len)));
    let edges = engine::silhouette(plan.as_deref().unwrap_or_default());
    client(|c| {
        c.edges = edges;
        c.label = label;
    });
}

/// Le texte de `msg` dans la langue du jeu, pour le dessiner sous le viseur. `None` si le jeu refuse le composant : rien
/// ne s'affiche.
fn say(host: &dyn ClientHost, msg: &Msg) -> Option<String> {
    match host.text_string(&crate::text_of(msg)) {
        Ok(text) => Some(text),
        Err(e) => {
            diag!("texte {} non traduit : {e:?}", msg.key);
            None
        }
    }
}

/// Le texte, centré sous le viseur.
pub fn hud(draw: &mut dyn DrawContext) {
    let Some(label) = client(|c| c.label.clone()) else {
        return;
    };
    let [width, height] = draw.size();
    let x = (width - draw.text_width(&label)) / 2.0;
    draw.text(&label, [x, height / 2.0 + 12.0], LABEL_COLOR, true);
}

/// Les contours des blocs concernés, cachés par ce qui est devant. Chaque bout est avancé de
/// `TOWARD_CAMERA` vers la caméra : sur l'arête exacte, la ligne se battrait avec les faces des blocs.
pub fn outline(draw: &mut dyn WorldDrawContext, camera: [f64; 3]) {
    const TOWARD_CAMERA: f64 = 0.02;
    let lift = |p: Pos| {
        let p = p.map(f64::from);
        let to = [camera[0] - p[0], camera[1] - p[1], camera[2] - p[2]];
        let length = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
        if length < 1e-6 {
            return p;
        }
        let k = TOWARD_CAMERA / length;
        [p[0] + to[0] * k, p[1] + to[1] * k, p[2] + to[2] * k]
    };
    let lines: Vec<WorldLine> = client(|c| {
        c.edges
            .iter()
            .map(|&Edge(a, b)| {
                WorldLine::new(lift(a), lift(b), OUTLINE_COLOR, OUTLINE_WIDTH, WorldDepth::Tested)
            })
            .collect()
    });
    if !lines.is_empty()
        && let Err(e) = draw.lines(&lines)
    {
        diag!("contours non dessinés : {e:?}");
    }
}

/// `mine_for_horizon:ready` : les limites du serveur.
pub fn on_ready(msg: ReadyMsg, _cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let max_blocks = u32::try_from(msg.max_blocks).unwrap_or(0);
    let max_depth = u32::try_from(msg.max_depth).unwrap_or(0);
    client(|c| {
        if max_blocks == 0 || max_depth == 0 {
            c.ready = None;
            c.edges.clear();
            c.label = None;
            return;
        }
        c.ready = Some((max_blocks, max_depth));
        if !c.told_ready {
            c.told_ready = true;
            diag!("serveur prêt (max_blocks={max_blocks}, max_depth={max_depth})");
        }
    });
    Ok(())
}

/// Le monde se ferme : on attend la réponse du prochain serveur.
pub fn reset() {
    client(|c| {
        c.ready = None;
        c.last_sent = None;
        c.edges.clear();
        c.label = None;
    });
}
