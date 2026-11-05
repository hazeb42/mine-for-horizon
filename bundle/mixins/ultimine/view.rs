// La vue des blocs du jeu pour le moteur (spec §3.3), commune au client et au serveur. Injecté
// comme `crate::game::ultimine_view`.
use super::Game;
use super::ultimine::{BlockInfo, BlockView, Pos};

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

pub(super) struct GameView<'g, 'r> {
    pub game: &'g Game<'r>,
}

impl BlockView for GameView<'_, '_> {
    fn block(&self, p: Pos) -> Option<BlockInfo> {
        let game = self.game;
        let [x, y, z] = p;
        let height = game.world.shape.min_y..game.world.shape.max_y();
        if !height.contains(&y) || !game.world.loaded(x, z) {
            return None;
        }
        let state = game.world.block(x, y, z);
        let facts = game.res.facts().get(state);
        let items = game.res.items();
        let name: &str = &facts.name;
        let harvestable =
            game.creative || !facts.requires_tool || items.correct_for_drops(game.held(), name);
        let selectable = !game.world.is_air(state)
            && !LIQUIDS.contains(&name)
            && facts.hardness >= 0.0
            && !game.world.block_entities.contains_key(&(x, y, z))
            && game.border.contains(f64::from(x), f64::from(z))
            && harvestable;
        let group = ORE_TAGS
            .iter()
            .find(|tag| items.block_in_tag(tag, name))
            .map_or_else(|| name.to_owned(), |tag| (*tag).to_owned());
        Some(BlockInfo { selectable, group })
    }
}
