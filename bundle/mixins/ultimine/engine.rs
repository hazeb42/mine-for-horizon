// Le moteur d'Ultimine : les formes, la configuration et les messages. Il n'importe rien du
// jeu, pour se tester seul (tests/engine). Injecté comme `crate::game::ultimine`.

pub const ID: &str = "ultimine";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Mine plusieurs blocs d'un coup en maintenant une touche.";
pub const CONFIG_FILE: &str = "ultimine.json";
pub const KEY: &str = "activate";
pub const KEY_LABEL: &str = "Activer";
pub const DEFAULT_KEY: &str = "key.keyboard.grave.accent";
pub const CHANNEL_STATE: &str = "ultimine:state";
pub const CHANNEL_READY: &str = "ultimine:ready";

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

    pub fn label(self) -> &'static str {
        match self {
            Shape::Free => "Libre",
            Shape::Tunnel1x2 => "Tunnel 1×2",
            Shape::Tunnel3x3 => "Tunnel 3×3",
            Shape::Square3x3 => "Carré 3×3",
            Shape::StairsUp => "Escalier montant",
            Shape::StairsDown => "Escalier descendant",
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
    /// une erreur, qui désactive le mod.
    pub fn from_json(text: &str) -> Result<Config, String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("JSON illisible : {e}"))?;
        let object = value.as_object().ok_or("le fichier doit être un objet JSON")?;
        let mut config = Config::default();
        if let Some(v) = object.get("max_blocks") {
            config.max_blocks = integer("max_blocks", v, 1, 1024)?;
        }
        if let Some(v) = object.get("max_depth") {
            config.max_depth = integer("max_depth", v, 1, 128)?;
        }
        if let Some(v) = object.get("fatigue_per_block") {
            config.fatigue_per_block = v
                .as_f64()
                .filter(|f| (0.0..=40.0).contains(f))
                .ok_or("fatigue_per_block doit être un nombre de 0 à 40")? as f32;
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

fn integer(key: &str, value: &serde_json::Value, min: u32, max: u32) -> Result<u32, String> {
    value
        .as_u64()
        .filter(|n| (u64::from(min)..=u64::from(max)).contains(n))
        .map(|n| n as u32)
        .ok_or_else(|| format!("{key} doit être un entier de {min} à {max}"))
}

fn boolean(key: &str, value: &serde_json::Value) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| format!("{key} doit être un booléen"))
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

/// `CHANNEL_READY` : les limites du serveur, `max_blocks = 0` si sa configuration est invalide.
pub fn encode_ready(config: Option<&Config>) -> [u8; 8] {
    let (blocks, depth) = config.map_or((0, 0), |c| (c.max_blocks, c.max_depth));
    let mut out = [0; 8];
    out[..4].copy_from_slice(&blocks.to_le_bytes());
    out[4..].copy_from_slice(&depth.to_le_bytes());
    out
}

pub fn decode_ready(data: &[u8]) -> Option<(u32, u32)> {
    let bytes: &[u8; 8] = data.try_into().ok()?;
    let [a, b, c, d, e, f, g, h] = *bytes;
    Some((u32::from_le_bytes([a, b, c, d]), u32::from_le_bytes([e, f, g, h])))
}

/// Si l'outil doit s'arrêter avant un bloc supplémentaire. Le facteur 2 réserve l'usure du bloc
/// visé, qui casse après les autres.
pub fn tool_must_stop(max_damage: u32, damage: u32, per_block: u32) -> bool {
    max_damage > 0 && per_block > 0 && max_damage.saturating_sub(damage) <= per_block.saturating_mul(2)
}

/// La fatigue à ajouter à celle que le jeu compte déjà pour un bloc récolté.
pub fn extra_fatigue(config: &Config) -> f32 {
    (config.fatigue_per_block - GAME_FATIGUE).max(0.0)
}

/// Le texte à l'écran : `Tunnel 3×3 · 9 blocs`, ou la forme seule sans bloc valide visé.
pub fn blocks_label(shape: Shape, count: Option<usize>) -> String {
    match count {
        Some(1) => format!("{} · 1 bloc", shape.label()),
        Some(n) => format!("{} · {n} blocs", shape.label()),
        None => shape.label().to_owned(),
    }
}
