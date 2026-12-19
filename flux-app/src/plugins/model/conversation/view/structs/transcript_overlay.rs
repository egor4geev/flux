use flux_plugin::api::ui::TranscriptState;

/// Local transcript overlay kept per message id (API 0.10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::plugins) struct TranscriptOverlay {
    pub(in crate::plugins) state: TranscriptState,
    pub(in crate::plugins) text: Option<String>,
    pub(in crate::plugins) action: String,
    pub(in crate::plugins) collapsed: bool,
}
