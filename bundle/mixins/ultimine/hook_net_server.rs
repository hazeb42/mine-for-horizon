// native_hooks::Game::native_net_from_server : les limites du serveur, côté client.
fn ultimine_on_net_server(game: &mut crate::game::Game<'_>, channel: &str, data: &[u8]) {
    game.ultimine_from_server(channel, data);
}
