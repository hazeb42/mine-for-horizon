// native_hooks::Game::native_client_level_unload : le serveur devra reconfirmer ses limites.
fn ultimine_on_unload(game: &mut crate::game::Game<'_>) {
    game.ultimine_level_unload();
}
