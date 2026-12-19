use crate::editor::model::lsp::store::Tone;

/// One line of server status for the status bar.
#[derive(Debug, PartialEq)]
pub(crate) struct StatusLine {
    pub(crate) text: String,
    pub(crate) tooltip: Option<String>,
    pub(crate) tone: Tone,
}
