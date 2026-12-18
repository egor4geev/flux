use crate::base::theme::UiColors;

/// How a message is drawn in its place.
pub(in crate::plugins::ui::conversation::view) struct Look {
    pub(in crate::plugins::ui::conversation::view) ui: UiColors,
    /// The column's width.
    pub(in crate::plugins::ui::conversation::view) column: f32,
    pub(in crate::plugins::ui::conversation::view) first_of_run: bool,
    pub(in crate::plugins::ui::conversation::view) last_of_run: bool,
    /// Revealed: how far its mark has faded (0–1).
    pub(in crate::plugins::ui::conversation::view) marked: Option<f32>,
}
