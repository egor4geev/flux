use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Font, Pixels, WindowTextSystem};

/// The widths of the code font's characters, each measured once.
#[derive(Clone)]
pub struct Measure {
    pub(in crate::model::wrap) text_system: Arc<WindowTextSystem>,
    pub(in crate::model::wrap) font: Font,
    pub(in crate::model::wrap) font_size: Pixels,
    /// ASCII widths; NaN until measured.
    pub(in crate::model::wrap) ascii: [f32; 128],
    pub(in crate::model::wrap) other: HashMap<char, f32>,
    /// Every printable ASCII character is as wide as a space: a line of them is counted without
    /// measuring each.
    pub(in crate::model::wrap) monospace: bool,
}
