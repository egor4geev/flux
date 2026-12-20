use std::cell::Cell;

use gpui::ScrollHandle;

use crate::flows::model::targets::TargetPickerMode;

/// The open target picker (one at a time, over the canvas like the block picker).
pub(in crate::flows::ui) struct TargetPicker {
    pub plugin: String,
    pub field: String,
    pub mode: TargetPickerMode,
    pub selected: usize,
    pub needs_scroll: Cell<bool>,
    pub scroll: ScrollHandle,
}
