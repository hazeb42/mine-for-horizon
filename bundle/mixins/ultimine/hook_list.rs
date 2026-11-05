// native_hooks::Game::native_mods : la ligne d'Ultimine dans Options > Mods.
fn ultimine_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::ultimine as engine;
    mods.push(crate::game::native_hooks::NativeMod {
        id: engine::ID.into(),
        title: format!("Ultimine {}", engine::VERSION),
        description: engine::DESCRIPTION.into(),
        keys: vec![[
            engine::KEY.into(),
            engine::KEY_LABEL.into(),
            engine::DEFAULT_KEY.into(),
        ]],
    });
}
