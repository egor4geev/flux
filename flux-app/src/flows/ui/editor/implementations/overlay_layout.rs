/// The builder chat's width: wider than the Inspector, a conversation needs the room.
pub(in crate::flows::ui) fn builder_panel_width(viewport_w: f32) -> f32 {
    (viewport_w * 0.44).clamp(300.0, 440.0)
}
