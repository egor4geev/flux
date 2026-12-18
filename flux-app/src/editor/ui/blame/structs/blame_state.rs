use std::cell::Cell;

use gpui::{Bounds, Pixels};

use crate::editor::ui::blame::{Annotations, GutterMenu, WidthGlide};

/// The editor's annotations and the gutter's menu.
#[derive(Default)]
pub struct BlameState {
    pub(in crate::editor::ui::blame) annotations: Option<Annotations>,
    pub(in crate::editor::ui::blame) menu: Option<GutterMenu>,
    /// Where the annotation column was drawn last (the mouse is matched against it).
    pub(crate) column: Option<Bounds<Pixels>>,
    /// The column's width on its way to a new one.
    pub(in crate::editor::ui::blame) width: Cell<WidthGlide>,
}
