// native_hooks::Game::native_destroy_block : casse les blocs supplémentaires, juste avant le bloc
// visé. Le mod n'annule jamais le cassage du jeu.
fn ultimine_on_destroy_block(game: &mut crate::game::Game<'_>, pos: [i32; 3]) {
    game.ultimine_on_destroy(pos);
}
