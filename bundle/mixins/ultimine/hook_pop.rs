// Game::pop_resource : le butin des blocs supplémentaires apparaît au bloc visé.
fn ultimine_on_pop(
    game: &mut crate::game::Game<'_>,
    pos: [i32; 3],
    stack: &mut horizon_client::items::ItemStack,
) -> core::ops::ControlFlow<()> {
    if game.ultimine_pop(pos, stack) {
        core::ops::ControlFlow::Break(())
    } else {
        core::ops::ControlFlow::Continue(())
    }
}
