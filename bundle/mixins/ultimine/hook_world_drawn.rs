// native_render::native_world_drawn : dessine les contours dans la frame.
fn ultimine_on_world_drawn(world: &mut crate::gfx::native_render::WorldDrawn<'_>) {
    crate::gfx::native_render::ultimine_preview::draw(world);
}
