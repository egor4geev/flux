/// Where to jump: line and column, one-based, as a person sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::go_to_line) struct Target {
    pub(in crate::editor::ui::go_to_line) line: usize,
    pub(in crate::editor::ui::go_to_line) column: Option<usize>,
}
