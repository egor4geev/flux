use std::time::Instant;

/// Active content shown inside the standalone top bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::standalone) enum StandaloneBarMode {
    #[default]
    Normal,
    /// Explicit user confirmation before sending a data refresh request to an agent chat.
    RefreshConfirm,
    /// Page-initiated question prompt waiting for explicit user confirmation.
    PageAsk { prompt: String, shown_at: Instant },
}
