use gpui::Div;

use crate::app::ui::memory_settings::Part;

/// A part as the page shows it: a line to press, and what is under it while it is open.
pub(in crate::app::ui::memory_settings) struct Folded {
    pub(in crate::app::ui::memory_settings) part: Part,
    pub(in crate::app::ui::memory_settings) title: &'static str,
    /// The total or the count, at the right.
    pub(in crate::app::ui::memory_settings) summary: String,
    pub(in crate::app::ui::memory_settings) body: Div,
}
