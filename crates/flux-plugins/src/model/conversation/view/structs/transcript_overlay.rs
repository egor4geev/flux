use flux_plugin::api::ui::TranscriptState;

/// Local transcript overlay kept per message id (API 0.10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TranscriptOverlay {
    pub(crate) state: TranscriptState,
    pub(crate) text: Option<String>,
    pub(crate) action: String,
    pub(crate) collapsed: bool,
}
