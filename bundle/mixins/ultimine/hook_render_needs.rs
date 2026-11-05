// native_render::native_render_needs : garde la profondeur du monde tant qu'il y a des contours.
fn ultimine_on_render_needs(needs: &mut crate::gfx::native_render::RenderNeeds) {
    needs.world_depth |= crate::gfx::native_render::ultimine_preview::has_edges();
}
