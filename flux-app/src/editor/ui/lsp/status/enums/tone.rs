#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::lsp::status) enum Tone {
    Quiet,
    Good,
    Busy,
    Warning,
    Error,
}
