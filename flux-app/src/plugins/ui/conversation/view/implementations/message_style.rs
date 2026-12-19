use gpui::Window;

/// The window is the one the user works in (a scenario in the background counts as such).
pub(in crate::plugins::ui::conversation) fn window_active(window: &Window) -> bool {
    #[cfg(feature = "scenario")]
    if crate::app::scenario::background() {
        return true;
    }
    window.is_window_active()
}
