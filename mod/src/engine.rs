// Le moteur de Mine for Horizon : les formes, la configuration, les messages et la règle du bon outil. Il
// n'importe rien du jeu, pour se tester seul (tests/engine). Son `serde_json` vient de la racine
// du crate : celui du SDK dans le mod, celui de crates.io dans les tests.

use crate::serde_json;
use std::collections::{BTreeMap, HashSet, VecDeque};

pub const ID: &str = "mine_for_horizon";
/// Le fichier de configuration, depuis le dossier du jeu : ce que le joueur ouvre, et ce que les messages citent.
pub const CONFIG_FILE: &str = "config/mine_for_horizon.json";
/// Le même fichier pour `ConfigPath` : l'API des fichiers part déjà du dossier `config/`, et ne laisse au mod que
/// `<id>.json` et ce qui est sous `<id>/`. Avec `CONFIG_FILE` (préfixe `config/`), le fichier n'est jamais créé.
pub const CONFIG_PATH: &str = "mine_for_horizon.json";
pub const KEY: &str = "activate";
pub const DEFAULT_KEY: &str = "key.keyboard.grave.accent";
pub const CHANNEL_STATE: &str = "mine_for_horizon:state";
pub const CHANNEL_READY: &str = "mine_for_horizon:ready";
/// La version du protocole des deux messages.
pub const PROTOCOL: &str = "1";

/// Les objets de Wands for Horizon ont un id `wands_for_horizon:…`, et ce sont tous des baguettes. Le mod partage avec
/// elles sa touche (`²` par défaut) : avec une baguette en main principale, la touche est à la baguette et Mine for
/// Horizon ne fait rien.
pub fn wand_in_hand(item_id: &str) -> bool {
    item_id.starts_with("wands_for_horizon:")
}

/// `config/mine_for_horizon.json` tel qu'il est créé s'il manque.
pub const DEFAULT_CONFIG_JSON: &str = r#"{
  "max_blocks": 64,
  "max_depth": 32,
  "fatigue_per_block": 0.1,
  "protect_tool": true,
  "gather_drops": true
}
"#;

/// Ce que le jeu ajoute déjà à la fatigue pour chaque bloc récolté.
const GAME_FATIGUE: f32 = 0.005;

pub type Pos = [i32; 3];

/// Les ids sont ceux de `Direction` dans vanilla.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Dir {
    const ALL: [Dir; 6] = [
        Dir::Down,
        Dir::Up,
        Dir::North,
        Dir::South,
        Dir::West,
        Dir::East,
    ];

    pub fn from_id(id: u8) -> Option<Dir> {
        Self::ALL.get(usize::from(id)).copied()
    }

    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn vector(self) -> Pos {
        match self {
            Dir::Down => [0, -1, 0],
            Dir::Up => [0, 1, 0],
            Dir::North => [0, 0, -1],
            Dir::South => [0, 0, 1],
            Dir::West => [-1, 0, 0],
            Dir::East => [1, 0, 0],
        }
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, Dir::Down | Dir::Up)
    }

    pub fn opposite(self) -> Dir {
        match self {
            Dir::Down => Dir::Up,
            Dir::Up => Dir::Down,
            Dir::North => Dir::South,
            Dir::South => Dir::North,
            Dir::West => Dir::East,
            Dir::East => Dir::West,
        }
    }

    pub fn from_normal(normal: Pos) -> Option<Dir> {
        Self::ALL.into_iter().find(|d| d.vector() == normal)
    }

    /// `Direction.fromYRot`.
    pub fn from_yaw(yaw: f32) -> Dir {
        let quarter = (f64::from(yaw) / 90.0 + 0.5).floor() as i64;
        [Dir::South, Dir::West, Dir::North, Dir::East][(quarter & 3) as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Free,
    Tunnel1x2,
    Tunnel3x3,
    Square3x3,
    StairsUp,
    StairsDown,
}

impl Shape {
    const ALL: [Shape; 6] = [
        Shape::Free,
        Shape::Tunnel1x2,
        Shape::Tunnel3x3,
        Shape::Square3x3,
        Shape::StairsUp,
        Shape::StairsDown,
    ];

    pub fn from_id(id: u8) -> Option<Shape> {
        Self::ALL.get(usize::from(id)).copied()
    }

    pub fn id(self) -> u8 {
        self as u8
    }

    /// La clé de langue du nom de la forme : le jeu la traduit dans la langue du joueur.
    pub fn name_key(self) -> &'static str {
        match self {
            Shape::Free => "mine_for_horizon.shape.free",
            Shape::Tunnel1x2 => "mine_for_horizon.shape.tunnel_1x2",
            Shape::Tunnel3x3 => "mine_for_horizon.shape.tunnel_3x3",
            Shape::Square3x3 => "mine_for_horizon.shape.square_3x3",
            Shape::StairsUp => "mine_for_horizon.shape.stairs_up",
            Shape::StairsDown => "mine_for_horizon.shape.stairs_down",
        }
    }

    pub fn next(self) -> Shape {
        Self::ALL[(usize::from(self.id()) + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Shape {
        Self::ALL[(usize::from(self.id()) + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub max_blocks: u32,
    pub max_depth: u32,
    pub fatigue_per_block: f32,
    pub protect_tool: bool,
    pub gather_drops: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_blocks: 64,
            max_depth: 32,
            fatigue_per_block: 0.1,
            protect_tool: true,
            gather_drops: true,
        }
    }
}

impl Config {
    /// Une clé absente prend sa valeur par défaut, une clé inconnue est ignorée. Le reste est
    /// une erreur, qui désactive le mod : la raison, que le chat montre au joueur.
    pub fn from_json(text: &str) -> Result<Config, Msg> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(unreadable)?;
        let object = value
            .as_object()
            .ok_or_else(|| Msg::plain(KEY_CONFIG_NOT_OBJECT))?;
        let mut config = Config::default();
        if let Some(v) = object.get("max_blocks") {
            config.max_blocks = integer("max_blocks", v, 1, 1024)?;
        }
        if let Some(v) = object.get("max_depth") {
            config.max_depth = integer("max_depth", v, 1, 128)?;
        }
        if let Some(v) = object.get("fatigue_per_block") {
            config.fatigue_per_block = number("fatigue_per_block", v, 0, 40)?;
        }
        if let Some(v) = object.get("protect_tool") {
            config.protect_tool = boolean("protect_tool", v)?;
        }
        if let Some(v) = object.get("gather_drops") {
            config.gather_drops = boolean("gather_drops", v)?;
        }
        Ok(config)
    }
}

/// La raison d'un fichier que le mod ne sait pas lire, avec les mots de l'analyseur (JSON ou UTF-8).
pub fn unreadable(why: impl std::fmt::Display) -> Msg {
    Msg::new(KEY_CONFIG_UNREADABLE, vec![MsgArg::Text(why.to_string())])
}

fn number(key: &str, value: &serde_json::Value, min: u32, max: u32) -> Result<f32, Msg> {
    value
        .as_f64()
        .filter(|f| (f64::from(min)..=f64::from(max)).contains(f))
        .map(|f| f as f32)
        .ok_or_else(|| out_of_range(KEY_CONFIG_NUMBER, key, min, max))
}

fn integer(key: &str, value: &serde_json::Value, min: u32, max: u32) -> Result<u32, Msg> {
    value
        .as_u64()
        .filter(|n| (u64::from(min)..=u64::from(max)).contains(n))
        .map(|n| n as u32)
        .ok_or_else(|| out_of_range(KEY_CONFIG_INTEGER, key, min, max))
}

fn out_of_range(message: &'static str, key: &str, min: u32, max: u32) -> Msg {
    Msg::new(
        message,
        vec![
            MsgArg::Text(key.to_string()),
            MsgArg::Count(min as usize),
            MsgArg::Count(max as usize),
        ],
    )
}

fn boolean(key: &str, value: &serde_json::Value) -> Result<bool, Msg> {
    value
        .as_bool()
        .ok_or_else(|| Msg::new(KEY_CONFIG_BOOLEAN, vec![MsgArg::Text(key.to_string())]))
}

/// Ce que le client dit au serveur (`CHANNEL_STATE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientState {
    pub active: bool,
    pub shape: Shape,
    pub face: Dir,
    pub facing: Dir,
}

impl ClientState {
    pub fn encode(&self) -> [u8; 4] {
        [
            u8::from(self.active),
            self.shape.id(),
            self.face.id(),
            self.facing.id(),
        ]
    }

    /// `None` pour tout ce qui n'est pas exactement ce que `encode` écrit : les octets d'un
    /// client ne sont vérifiés par personne d'autre.
    pub fn decode(data: &[u8]) -> Option<ClientState> {
        let &[active, shape, face, facing] = data else {
            return None;
        };
        let active = match active {
            0 => false,
            1 => true,
            _ => return None,
        };
        let facing = Dir::from_id(facing).filter(|d| !d.is_vertical())?;
        Some(ClientState {
            active,
            shape: Shape::from_id(shape)?,
            face: Dir::from_id(face)?,
            facing,
        })
    }
}

/// Additionne les pas de molette : un pavé tactile en envoie des fractions, et chaque événement
/// ne doit pas changer de forme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    sum: f32,
}

impl Wheel {
    pub const fn new() -> Self {
        Wheel { sum: 0.0 }
    }

    /// Les pas entiers atteints, dans le sens de `steps`. Changer de sens oublie le reste.
    pub fn push(&mut self, steps: f32) -> i32 {
        if self.sum * steps < 0.0 {
            self.sum = 0.0;
        }
        self.sum += steps;
        let whole = self.sum.trunc();
        self.sum -= whole;
        whole as i32
    }
}

/// Si l'outil doit s'arrêter avant un bloc supplémentaire. Le facteur 2 réserve l'usure du bloc
/// visé, qui casse après les autres.
pub fn tool_must_stop(max_damage: u32, damage: u32, per_block: u32) -> bool {
    max_damage > 0 && per_block > 0 && max_damage.saturating_sub(damage) <= per_block.saturating_mul(2)
}

/// Une règle du composant `minecraft:tool` : les blocs visés (un id ou un `#tag`) et, si la règle le
/// dit, si l'outil est le bon pour le butin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolRule {
    pub blocks: Vec<String>,
    pub correct_for_drops: Option<bool>,
}

/// `Tool.isCorrectForDrops` de vanilla : la première règle qui vise le bloc et qui dit quelque chose
/// du butin décide, sinon l'outil n'est pas le bon.
pub fn correct_for_drops(rules: &[ToolRule], targets: impl Fn(&str) -> bool) -> bool {
    rules
        .iter()
        .find_map(|rule| {
            let decides = rule.correct_for_drops?;
            rule.blocks.iter().any(|b| targets(b)).then_some(decides)
        })
        .unwrap_or(false)
}

/// `Player.hasCorrectToolForDrops`. L'API ne dit pas si un bloc demande le bon outil
/// (`requiresCorrectToolForDrops`) : `needs_tool` vient d'un tag, voir `view.rs`.
pub fn harvestable(creative: bool, needs_tool: bool, correct_tool: bool) -> bool {
    creative || !needs_tool || correct_tool
}

/// La fatigue à ajouter à celle que le jeu compte déjà pour un bloc récolté.
pub fn extra_fatigue(config: &Config) -> f32 {
    (config.fatigue_per_block - GAME_FATIGUE).max(0.0)
}

// ---------------------------------------------------------------------------------------------
// Les textes du joueur : une clé de langue et ses arguments, que le jeu traduit dans la langue de celui qui lit
// ---------------------------------------------------------------------------------------------

/// Le texte sous le viseur : la forme et le nombre de blocs, au singulier ou au pluriel.
pub const KEY_HUD_ONE: &str = "mine_for_horizon.hud.one";
pub const KEY_HUD_MANY: &str = "mine_for_horizon.hud.many";
/// Le message du chat quand la configuration est invalide : la raison, puis le fichier.
pub const KEY_DISABLED: &str = "mine_for_horizon.disabled";
/// Les raisons.
pub const KEY_CONFIG_UNREADABLE: &str = "mine_for_horizon.config.unreadable";
pub const KEY_CONFIG_NOT_OBJECT: &str = "mine_for_horizon.config.not_object";
pub const KEY_CONFIG_NUMBER: &str = "mine_for_horizon.config.number";
pub const KEY_CONFIG_INTEGER: &str = "mine_for_horizon.config.integer";
pub const KEY_CONFIG_BOOLEAN: &str = "mine_for_horizon.config.boolean";

/// Les clés de langue que le moteur nomme, sans celles des noms de formes (`Shape::name_key`). Les tests vérifient
/// que les deux langues les ont.
#[allow(dead_code)] // lue par les tests du moteur, pas par le mod
pub const KEYS: [&str; 8] = [
    KEY_HUD_ONE,
    KEY_HUD_MANY,
    KEY_DISABLED,
    KEY_CONFIG_UNREADABLE,
    KEY_CONFIG_NOT_OBJECT,
    KEY_CONFIG_NUMBER,
    KEY_CONFIG_INTEGER,
    KEY_CONFIG_BOOLEAN,
];

/// Un texte pour le joueur, avant sa traduction : la clé de langue et les arguments de ses `%s`, dans l'ordre. Le moteur
/// n'écrit aucun mot : le jeu (`Text::translate` côté serveur, `text_string` côté client) en fait le texte de la langue
/// de celui qui le lit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    pub key: &'static str,
    pub args: Vec<MsgArg>,
}

/// Un argument d'un `Msg`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MsgArg {
    /// Un texte déjà écrit tel qu'il s'affiche : le nom d'un réglage, les mots de l'analyseur.
    Text(String),
    /// Une clé de langue, traduite à son tour : le nom d'une forme.
    Key(String),
    /// Un nombre, écrit en chiffres.
    Count(usize),
}

impl Msg {
    fn new(key: &'static str, args: Vec<MsgArg>) -> Msg {
        Msg { key, args }
    }

    fn plain(key: &'static str) -> Msg {
        Msg::new(key, Vec::new())
    }
}

/// Le texte à l'écran : `Tunnel 3×3 · 9 blocs`, ou la forme seule sans bloc valide visé.
pub fn blocks_label(shape: Shape, count: Option<usize>) -> Msg {
    let name = || MsgArg::Key(shape.name_key().to_string());
    match count {
        Some(1) => Msg::new(KEY_HUD_ONE, vec![name()]),
        Some(n) => Msg::new(KEY_HUD_MANY, vec![name(), MsgArg::Count(n)]),
        None => Msg::plain(shape.name_key()),
    }
}

/// Ce que le moteur doit savoir d'une case. `selectable` et `group` suivent la spec, §3.3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockInfo {
    pub selectable: bool,
    pub group: String,
}

pub trait BlockView {
    /// `None` pour un chunk non chargé ou hors des limites de hauteur.
    fn block(&self, p: Pos) -> Option<BlockInfo>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub origin: Pos,
    pub face: Dir,
    pub facing: Dir,
    pub feet_y: i32,
    pub shape: Shape,
}

/// Les blocs à casser, le bloc visé en tête et sans doublon. `[origin]` seul si le bloc visé
/// n'est pas sélectionnable.
pub fn plan<V: BlockView + ?Sized>(view: &V, req: &Request, cfg: &Config) -> Vec<Pos> {
    let origin = req.origin;
    let Some(first) = view.block(origin).filter(|b| b.selectable) else {
        return vec![origin];
    };
    let limit = cfg.max_blocks as usize;
    match req.shape {
        Shape::Free => free(view, origin, &first.group, limit),
        _ => shaped(view, req, cfg, limit),
    }
}

/// Parcours en largeur sur les 26 voisins, à travers le groupe du bloc visé.
fn free<V: BlockView + ?Sized>(view: &V, origin: Pos, group: &str, limit: usize) -> Vec<Pos> {
    let mut out = vec![origin];
    let mut seen = HashSet::from([origin]);
    let mut queue = VecDeque::from([origin]);
    while let Some(at) = queue.pop_front() {
        for delta in neighbours() {
            if out.len() >= limit {
                return out;
            }
            let next = add(at, delta);
            if !seen.insert(next) {
                continue;
            }
            if view
                .block(next)
                .is_some_and(|b| b.selectable && b.group == group)
            {
                out.push(next);
                queue.push_back(next);
            }
        }
    }
    out
}

/// Les 26 voisins, les faces d'abord pour casser au plus près.
fn neighbours() -> Vec<Pos> {
    let mut all = Vec::with_capacity(26);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if [x, y, z] != [0, 0, 0] {
                    all.push([x, y, z]);
                }
            }
        }
    }
    all.sort_by_key(|d: &Pos| d.iter().map(|v| v.abs()).sum::<i32>());
    all
}

/// Tunnels, carré et escaliers : toutes les cases sélectionnables, couche par couche. Une case
/// absente ou non sélectionnable est sautée, et ne compte pas dans la limite.
fn shaped<V: BlockView + ?Sized>(view: &V, req: &Request, cfg: &Config, limit: usize) -> Vec<Pos> {
    let mut out = vec![req.origin];
    let mut seen = HashSet::from([req.origin]);
    let layers = if req.shape == Shape::Square3x3 {
        1
    } else {
        cfg.max_depth as i32
    };
    for i in 0..layers {
        for cell in layer(req, i) {
            if out.len() >= limit {
                return out;
            }
            if seen.insert(cell) && view.block(cell).is_some_and(|b| b.selectable) {
                out.push(cell);
            }
        }
    }
    out
}

/// Les cases de la couche `i`, spec §3.2.
fn layer(req: &Request, i: i32) -> Vec<Pos> {
    const UP: Pos = [0, 1, 0];
    let d = req.face.opposite();
    let along = add(req.origin, scale(d.vector(), i));
    match req.shape {
        Shape::Free => Vec::new(),
        Shape::Tunnel1x2 => {
            let v = if d.is_vertical() {
                req.facing.vector()
            } else if req.origin[1] > req.feet_y {
                scale(UP, -1)
            } else {
                UP
            };
            vec![along, add(along, v)]
        }
        Shape::Tunnel3x3 | Shape::Square3x3 => {
            let (u, w) = cross_axes(d);
            let mut cells = Vec::with_capacity(9);
            for a in -1..=1 {
                for b in -1..=1 {
                    cells.push(add(add(along, scale(u, a)), scale(w, b)));
                }
            }
            cells
        }
        Shape::StairsUp => stairs(req.origin, add(req.facing.vector(), UP), i),
        Shape::StairsDown => stairs(req.origin, add(req.facing.vector(), scale(UP, -1)), i),
    }
}

/// Une marche : une colonne de 3 blocs de haut, assez pour y marcher.
fn stairs(origin: Pos, step: Pos, i: i32) -> Vec<Pos> {
    let base = add(origin, scale(step, i));
    (0..3).map(|k| add(base, [0, k, 0])).collect()
}

/// Les deux axes du plan perpendiculaire à `d`.
fn cross_axes(d: Dir) -> (Pos, Pos) {
    match d {
        Dir::Down | Dir::Up => ([1, 0, 0], [0, 0, 1]),
        Dir::North | Dir::South => ([0, 1, 0], [1, 0, 0]),
        Dir::West | Dir::East => ([0, 1, 0], [0, 0, 1]),
    }
}

fn add(a: Pos, b: Pos) -> Pos {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: Pos, by: i32) -> Pos {
    [a[0] * by, a[1] * by, a[2] * by]
}

/// Un segment d'un bloc de long entre deux coins, le plus petit en premier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Edge(pub Pos, pub Pos);

/// Les arêtes du contour : un segment reste si 1 ou 3 blocs le touchent, ou 2 blocs en
/// diagonale. Sinon il est à l'intérieur d'une surface ou du volume.
pub fn silhouette(blocks: &[Pos]) -> Vec<Edge> {
    let unique: HashSet<Pos> = blocks.iter().copied().collect();
    let mut touching: BTreeMap<Edge, Vec<Pos>> = BTreeMap::new();
    for &block in &unique {
        for edge in block_edges(block) {
            touching.entry(edge).or_default().push(block);
        }
    }
    touching
        .into_iter()
        .filter(|(edge, around)| match around.as_slice() {
            [_] | [_, _, _] => true,
            [a, b] => (0..3).all(|axis| edge.0[axis] != edge.1[axis] || a[axis] != b[axis]),
            _ => false,
        })
        .map(|(edge, _)| edge)
        .collect()
}

fn block_edges(block: Pos) -> Vec<Edge> {
    let mut edges = Vec::with_capacity(12);
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for du in 0..=1 {
            for dv in 0..=1 {
                let mut start = block;
                start[u] += du;
                start[v] += dv;
                let mut end = start;
                end[axis] += 1;
                edges.push(Edge(start, end));
            }
        }
    }
    edges
}
