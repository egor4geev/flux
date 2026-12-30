use std::time::Instant;

use flux_run::{FailureSnapshot, TestId};
use gpui::{ScrollHandle, Task};

/// The card over the output: what of a failed test goes to the agent, and where to.
pub(in crate::run::ui::panel) struct FailureCard {
    pub(in crate::run::ui::panel) tab: u64,
    pub(in crate::run::ui::panel) test: TestId,
    /// When the run it is from began: the next one has another failure to show.
    pub(in crate::run::ui::panel) run: Option<Instant>,
    /// None while it is being made.
    pub(in crate::run::ui::panel) snapshot: Option<FailureSnapshot>,
    pub(in crate::run::ui::panel) _making: Task<()>,
    pub(in crate::run::ui::panel) scroll: ScrollHandle,
}
