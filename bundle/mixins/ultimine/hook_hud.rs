// native_hooks::Game::native_hud : le texte sous le viseur.
fn ultimine_on_hud(game: &mut crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch) {
    game.ultimine_hud(batch);
}
