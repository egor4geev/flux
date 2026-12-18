#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor::ui::scrollbar) struct Drag {
    pub(in crate::editor::ui::scrollbar) vertical: bool,
    /// Where in the thumb the mouse took it, from its start.
    pub(in crate::editor::ui::scrollbar) grab: f32,
    /// Where the press was, and whether the mouse has moved off it since.
    pub(in crate::editor::ui::scrollbar) origin: f32,
    pub(in crate::editor::ui::scrollbar) moved: bool,
}
