// Game::spawn_orbs : l'XP des blocs supplémentaires apparaît au bloc visé.
fn ultimine_on_orbs(
    game: &mut crate::game::Game<'_>,
    at: [f64; 3],
    value: u32,
) -> core::ops::ControlFlow<()> {
    if game.ultimine_orbs(at, value) {
        core::ops::ControlFlow::Break(())
    } else {
        core::ops::ControlFlow::Continue(())
    }
}
