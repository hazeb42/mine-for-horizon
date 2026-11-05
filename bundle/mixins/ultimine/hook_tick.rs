// native_hooks::Game::native_tick : l'état envoyé au serveur.
fn ultimine_on_tick(game: &mut crate::game::Game<'_>) {
    game.ultimine_client_tick();
}
