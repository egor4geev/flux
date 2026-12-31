use flux_base::icons::IconName;
use gpui::Hsla;

/// A question folded into a line.
pub(in crate::ui::cards) struct FoldedCard {
    pub(in crate::ui::cards) id: String,
    pub(in crate::ui::cards) glyph: IconName,
    pub(in crate::ui::cards) color: Hsla,
    pub(in crate::ui::cards) title: String,
    /// The command, the question itself.
    pub(in crate::ui::cards) detail: String,
    /// The detail is code.
    pub(in crate::ui::cards) code: bool,
}
