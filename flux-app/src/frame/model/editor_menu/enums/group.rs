/// The menu's groups, separated, in the order of JetBrains IDEs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame::model::editor_menu) enum Group {
    ContextActions,
    Clipboard,
    CopyPath,
    Code,
    Reformat,
    Claude,
    Git,
    OpenIn,
}
