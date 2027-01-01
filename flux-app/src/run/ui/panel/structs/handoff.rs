use flux_run::TestId;
use gpui::{FocusHandle, Task};

use crate::run::api::AgentTarget;
use crate::run::ui::panel::{FailureCard, SentTest};

/// Failed tests on their way to the agent.
pub(in crate::run::ui::panel) struct Handoff {
    /// As the window said last.
    pub(in crate::run::ui::panel) target: AgentTarget,
    pub(in crate::run::ui::panel) card: Option<FailureCard>,
    pub(in crate::run::ui::panel) card_focus: FocusHandle,
    /// The test of a tab one click sends, while what it says is being gathered.
    pub(in crate::run::ui::panel) sending: Option<(u64, TestId, Task<()>)>,
    pub(in crate::run::ui::panel) sent: Vec<SentTest>,
}
