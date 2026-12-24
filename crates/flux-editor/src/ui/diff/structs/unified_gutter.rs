use std::rc::Rc;

use flux_base::theme::UiColors;
use gpui::Entity;

use crate::Editor;
use crate::model::diff::Unified;

/// The gutter of the unified text for a frame.
pub(in crate::ui::diff) struct UnifiedGutter {
    pub(in crate::ui::diff) editor: Entity<Editor>,
    pub(in crate::ui::diff) unified: Rc<Unified>,
    /// The width of a column of numbers: the old text's, then the new one's.
    pub(in crate::ui::diff) column: f32,
    pub(in crate::ui::diff) current: usize,
    /// The blocks the commit leaves out, index-aligned with the model's; empty — none can be.
    pub(in crate::ui::diff) left_out: Vec<bool>,
    pub(in crate::ui::diff) ui: UiColors,
}
