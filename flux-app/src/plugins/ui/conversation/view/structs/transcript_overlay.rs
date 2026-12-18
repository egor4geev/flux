use flux_plugin::api::ui::TranscriptState;

/// Local transcript overlay kept per message id (API 0.10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::plugins::ui::conversation::view) struct TranscriptOverlay {
    pub(in crate::plugins::ui::conversation::view) state: TranscriptState,
    pub(in crate::plugins::ui::conversation::view) text: Option<String>,
    pub(in crate::plugins::ui::conversation::view) action: String,
    pub(in crate::plugins::ui::conversation::view) collapsed: bool,
}
