use crate::api::BoardNetworkAction;
use crate::api::standalone::{StandaloneChatTarget, StandalonePageBounds};

/// Events emitted by [`StandaloneBoard`](crate::standalone::StandaloneBoard) for the host.
#[derive(Clone, Debug, PartialEq)]
pub enum StandaloneEvent {
    /// User left full-screen mode (Back button or Esc); `last_id` is the board currently shown.
    Back { last_id: String },
    /// User navigated to a neighboring board in the gallery sequence.
    Navigated { id: String, index: usize },
    /// Stage rectangle changed or was occluded/revealed (for positioning a native web view).
    PageBoundsChanged(StandalonePageBounds),
    /// User explicitly confirmed refreshing the board's data via an agent in `target`.
    RefreshData {
        id: String,
        target: StandaloneChatTarget,
        prompt: String,
    },
    /// User asked to open or send a question about the board to an agent chat.
    AskAgent {
        id: String,
        target: StandaloneChatTarget,
        prompt: Option<String>,
    },
    /// Record that the board was viewed in full screen so storage can update `opened_at_unix`.
    MarkOpened { id: String },
    /// User interacted with the standalone board's inline network permission controls.
    Network(BoardNetworkAction),
    /// Closing transition finished; host may drop the inert standalone view.
    CloseFinished,
}
