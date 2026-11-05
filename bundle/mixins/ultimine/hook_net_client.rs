// native_hooks::Game::native_net_from_client : l'état d'un joueur, côté serveur.
fn ultimine_on_net_client(game: &mut crate::game::Game<'_>, player: u128, channel: &str, data: &[u8]) {
    game.ultimine_from_client(player, channel, data);
}
