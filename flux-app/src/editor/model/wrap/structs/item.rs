/// A character of a line with its width and the display column it starts at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor::model::wrap) struct Item {
    pub(in crate::editor::model::wrap) c: char,
    pub(in crate::editor::model::wrap) width: f32,
    pub(in crate::editor::model::wrap) display: u32,
}
