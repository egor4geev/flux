use std::time::Instant;

/// Smooth spring glide for an Automations overlay panel (0.0 closed ↔ 1.0 open), following
/// `motion::SMOOTH`, respecting `motion::enabled()`, and emitting strictly 0 frames once settled.
#[derive(Debug, Clone, Copy)]
pub(in crate::flows::ui::editor) struct PanelGlide {
    pub(in crate::flows::ui::editor) open: bool,
    pub(in crate::flows::ui::editor) from: f32,
    pub(in crate::flows::ui::editor) to: f32,
    pub(in crate::flows::ui::editor) since: Instant,
}
