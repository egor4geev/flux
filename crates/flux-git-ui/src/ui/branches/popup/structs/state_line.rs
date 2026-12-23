use gpui::{Action, Hsla, SharedString};

use flux_base::icons::IconName;

/// The line under the search field: a glyph (none — a dot pulsing while git works), a text and what
/// to do about it.
pub(in crate::ui::branches::popup) struct StateLine {
    pub(in crate::ui::branches::popup) glyph: Option<IconName>,
    pub(in crate::ui::branches::popup) color: Hsla,
    pub(in crate::ui::branches::popup) text: SharedString,
    pub(in crate::ui::branches::popup) action: Option<(&'static str, Box<dyn Action>)>,
}
