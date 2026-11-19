// Les blocs du jeu tels que le moteur les voit (spec §3.3), lus par l'API du même côté que l'appel :
// le monde du client pour l'aperçu, celui du serveur pour la casse.

use crate::engine::{self, BlockInfo, BlockView, Pos, ToolRule};
use mod_api::{BlockMetadata, HostBlockStates};
use mod_api::{Hand, Host, ItemStack, LevelRef, PlayerRef, Tag};

const ORE_TAGS: [&str; 8] = [
    "minecraft:coal_ores",
    "minecraft:iron_ores",
    "minecraft:copper_ores",
    "minecraft:gold_ores",
    "minecraft:redstone_ores",
    "minecraft:emerald_ores",
    "minecraft:lapis_ores",
    "minecraft:diamond_ores",
];
const LIQUIDS: [&str; 3] = ["minecraft:water", "minecraft:lava", "minecraft:bubble_column"];
const AIRS: [&str; 3] = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];
/// L'API ne lit pas `requiresCorrectToolForDrops`. Dans vanilla, presque tous les blocs à miner à
/// la pioche le demandent (pierres, minerais, obsidienne), et presque aucun autre.
const NEEDS_TOOL_TAG: &str = "minecraft:mineable/pickaxe";

/// L'outil tenu, tel que le composant `minecraft:tool` le décrit.
#[derive(Clone, Debug, Default)]
pub struct Tool {
    pub rules: Vec<ToolRule>,
    /// L'usure par bloc cassé (`damage_per_block`, 1 par défaut dans vanilla).
    pub damage_per_block: u32,
}

impl Tool {
    /// L'outil de `stack`, `None` pour un objet qui n'en est pas un.
    pub fn of(host: &dyn Host, stack: &ItemStack) -> Option<Tool> {
        let tag = host.item_default_component(stack.item(), "minecraft:tool")?;
        let rules = match tag.get("rules") {
            Some(Tag::List(rules)) => rules.iter().map(rule).collect(),
            _ => Vec::new(),
        };
        let damage_per_block = match tag.get("damage_per_block") {
            Some(Tag::Int(n)) => u32::try_from(*n).unwrap_or(0),
            _ => 1,
        };
        Some(Tool {
            rules,
            damage_per_block,
        })
    }
}

fn rule(tag: &Tag) -> ToolRule {
    let blocks = match tag.get("blocks") {
        Some(Tag::String(one)) => one.to_string().ok().into_iter().collect(),
        Some(Tag::List(many)) => many
            .iter()
            .filter_map(|b| match b {
                Tag::String(s) => s.to_string().ok(),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let correct_for_drops = match tag.get("correct_for_drops") {
        Some(Tag::Byte(b)) => Some(*b != 0),
        _ => None,
    };
    ToolRule {
        blocks,
        correct_for_drops,
    }
}

/// Le monde d'un joueur, avec ce qu'il tient et son mode de jeu.
pub struct HostView<'h> {
    host: &'h dyn Host,
    level: LevelRef,
    creative: bool,
    tool: Option<Tool>,
    /// `[min_y, min_y + hauteur)`.
    heights: (i32, i32),
    /// `[min_x, min_z, max_x, max_z]`. Le client ne la lit pas : seul le serveur l'applique.
    border: Option<[f64; 4]>,
}

impl<'h> HostView<'h> {
    pub fn of_player(host: &'h dyn Host, player: PlayerRef, border: bool) -> Option<HostView<'h>> {
        let level = player.level(host)?;
        let (min_y, height) = level.height(host)?;
        let creative = player.is_creative(host).unwrap_or(false);
        let tool = held(host, player).and_then(|stack| Tool::of(host, &stack));
        let border = if border { level.world_border(host) } else { None };
        Some(HostView {
            host,
            level,
            creative,
            tool,
            heights: (min_y, min_y + height),
            border,
        })
    }
}

/// L'objet en main principale, `None` pour une main vide.
pub fn held(host: &dyn Host, player: PlayerRef) -> Option<ItemStack> {
    host.living(player.entity())?
        .hand_item(host, Hand::Main)
        .filter(|stack| stack.count() > 0)
}

impl BlockView for HostView<'_> {
    fn block(&self, p: Pos) -> Option<BlockInfo> {
        let host = self.host;
        if !(self.heights.0..self.heights.1).contains(&p[1]) || !self.level.is_loaded(host, p) {
            return None;
        }
        let state = self.level.block_state(host, p)?;
        let block = self.level.block(host, p)?;
        let states = host.block_states();
        let name = states.name(block).ok()?.to_owned();
        let in_tag = |tag: &str| host.block_in_tag(block, tag).unwrap_or(false);
        let targets = |b: &str| match b.strip_prefix('#') {
            Some(tag) => in_tag(tag),
            None => b == name,
        };
        let correct = self
            .tool
            .as_ref()
            .is_some_and(|t| engine::correct_for_drops(&t.rules, targets));
        let harvestable = engine::harvestable(self.creative, in_tag(NEEDS_TOOL_TAG), correct);
        // Le coin nord-ouest du bloc, comme `WorldBorder.isWithinBounds(BlockPos)` : un bloc à cheval
        // sur la bordure se casse encore, comme à la main.
        let inside_border = self.border.is_none_or(|[min_x, min_z, max_x, max_z]| {
            let (x, z) = (f64::from(p[0]), f64::from(p[2]));
            (min_x..max_x).contains(&x) && (min_z..max_z).contains(&z)
        });
        let selectable = !AIRS.contains(&name.as_str())
            && !LIQUIDS.contains(&name.as_str())
            && states.destroy_speed(state).is_some_and(|h| h >= 0.0)
            && states.has_block_entity(state) == Some(false)
            && inside_border
            && harvestable;
        let group = ORE_TAGS
            .iter()
            .find(|tag| in_tag(tag))
            .map_or(name, |tag| (*tag).to_owned());
        Some(BlockInfo { selectable, group })
    }
}

/// Si l'outil tenu doit s'arrêter avant un bloc supplémentaire, pour ne pas casser.
pub fn tool_must_stop(host: &dyn Host, player: PlayerRef) -> bool {
    let Some(stack) = held(host, player) else {
        return false;
    };
    let Some(max_damage) = host.max_damage(stack.item()) else {
        return false;
    };
    let per_block = Tool::of(host, &stack).map_or(0, |t| t.damage_per_block);
    engine::tool_must_stop(max_damage, stack.damage(), per_block)
}
