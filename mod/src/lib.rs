//! Mine for Horizon : maintenir une touche, voir les blocs concernés, changer de forme à la
//! molette, puis miner un bloc pour casser les autres. Réécrit à partir du comportement d'un mod de
//! minage groupé de Minecraft, sans son code, sur l'API publique d'Horizon (crédit dans le README).
//!
//! - `engine.rs` : les formes, la configuration et les messages, sans rien du jeu (tests/engine).
//! - `view.rs` : les blocs du jeu tels que le moteur les voit, côté client et côté serveur.
//! - `net.rs` : les deux messages entre le client et le serveur.
//! - `server.rs` : la casse des blocs supplémentaires et le butin regroupé.
//! - `client.rs` : la touche, la molette, le texte à l'écran et les contours.

/// Un diagnostic sur la sortie d'erreur du jeu. Le SDK ne passe pas de journal aux mods, et le
/// `log` de crates.io serait une autre copie du crate, sans logger branché.
macro_rules! diag {
    ($($arg:tt)*) => { eprintln!("mine_for_horizon: {}", format_args!($($arg)*)) };
}

mod client;
mod engine;
mod net;
mod server;
mod view;

// Le serde_json du SDK, que `engine.rs` lit par `crate::serde_json`.
use mod_api::serde_json;
use engine::{Msg, MsgArg};
use mod_api::{
    self, BlockDropsEvent, BreakBlockEvent, ClientHost, ClientLevelUnloadEvent,
    ClientTickPostEvent, Flow, Hooks, LevelHost, MouseScrollingEvent, Registrar,
    RegistrationContext, RenderGuiPostEvent, RenderLevelStage, RenderLevelStageEvent, ServerHost, ServerTickEvent,
    ServerTickPhase, Text,
};

/// Le texte du jeu d'un message du moteur : une clé de langue et ses arguments, que le jeu traduit dans la langue de
/// celui qui lit.
fn text_of(msg: &Msg) -> Text {
    let args = msg
        .args
        .iter()
        .map(|arg| match arg {
            MsgArg::Text(text) => Text::literal(text.as_str()),
            MsgArg::Key(key) => Text::translate(key.as_str(), Vec::new()),
            MsgArg::Count(count) => Text::literal(count.to_string()),
        })
        .collect();
    Text::translate(msg.key, args)
}

#[derive(Default)]
struct MineForHorizon;

#[mod_api::horizon_mod]
impl Hooks for MineForHorizon {
    /// La touche (Options > Commandes) et les deux messages.
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        client::register_key(r);
        net::register(r);
    }

    /// Un joueur casse un bloc : le mod casse d'abord les blocs supplémentaires, puis le jeu casse
    /// le bloc visé comme d'habitude.
    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        server::on_break(host, event.pos);
        Flow::Continue
    }

    /// Le butin d'un bloc supplémentaire, que le mod garde pour le poser au bloc visé.
    fn block_drops(&self, _level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        server::on_drops(event);
        Flow::Continue
    }

    /// L'horloge du serveur : un état de touche sans nouvelles depuis 2 s ne compte plus.
    fn server_tick(&self, _host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            server::on_tick();
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        client::tick(host);
    }

    /// La molette change de forme tant que la touche est enfoncée, à la place de la barre d'objets.
    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        client::wheel(host, event.scroll[1])
    }

    /// Le texte sous le viseur.
    fn render_gui_post(&self, _host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        client::hud(&mut *event.draw);
    }

    /// Les contours, après l'eau et le verre pour rester visibles à travers.
    fn render_level_stage(&self, _host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if event.stage == RenderLevelStage::AfterTranslucentBlocks {
            client::outline(&mut *event.draw, event.view.camera);
        }
    }

    fn client_level_unload(&self, _host: &mut dyn ClientHost, _event: &mut ClientLevelUnloadEvent<'_>) {
        client::reset();
    }
}
