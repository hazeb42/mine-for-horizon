// native_hooks::Game::native_wheel : la molette change de forme quand le mod est actif.
fn ultimine_on_wheel(game: &mut crate::game::Game<'_>, steps: f32, claimed: &mut bool) {
    game.ultimine_wheel(steps, claimed);
}
