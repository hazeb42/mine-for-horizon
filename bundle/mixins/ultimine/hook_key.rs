// native_hooks::Game::native_key : la touche d'activation.
fn ultimine_on_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    game.ultimine_key(key, pressed);
}
