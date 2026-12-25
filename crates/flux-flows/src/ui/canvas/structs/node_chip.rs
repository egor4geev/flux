use flux_base::icons::IconName;
use gpui::{Hsla, SharedString};

/// A short fact about a block on its card.
pub(in crate::ui::canvas) struct NodeChip {
    pub(in crate::ui::canvas) glyph: Option<IconName>,
    pub(in crate::ui::canvas) text: SharedString,
    pub(in crate::ui::canvas) tone: Option<Hsla>,
}
