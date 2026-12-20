/// The builder chat's width: wider than the Inspector, a conversation needs the room.
pub(in crate::flows) fn builder_panel_width(viewport_w: f32) -> f32 {
    (viewport_w * 0.44).clamp(300.0, 440.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_panel_width_respects_both_limits() {
        assert_eq!(builder_panel_width(400.0), 300.0);
        assert_eq!(builder_panel_width(800.0), 352.0);
        assert_eq!(builder_panel_width(1400.0), 440.0);
    }
}
