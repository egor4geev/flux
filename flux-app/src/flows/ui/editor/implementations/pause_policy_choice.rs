use flux_flow::PausePolicy;
use flux_flow::model::DEFAULT_STALE_AFTER_SECS;

use crate::flows::ui::editor::PausePolicyChoice;
use crate::i18n::tr;

impl PausePolicyChoice {
    pub(in crate::flows::ui::editor) fn from_policy(policy: PausePolicy) -> Self {
        match policy {
            PausePolicy::QueueAndRun => Self::QueueAndRun,
            PausePolicy::WaitUntilStaleThenDigest { .. } => Self::WaitUntilStale,
            PausePolicy::DropWhilePaused => Self::DropWhilePaused,
        }
    }

    pub(in crate::flows::ui::editor) fn to_policy(self) -> PausePolicy {
        match self {
            Self::QueueAndRun => PausePolicy::QueueAndRun,
            Self::WaitUntilStale => PausePolicy::WaitUntilStaleThenDigest {
                max_wait_secs: DEFAULT_STALE_AFTER_SECS,
            },
            Self::DropWhilePaused => PausePolicy::DropWhilePaused,
        }
    }

    pub(in crate::flows::ui) fn label(self) -> &'static str {
        match self {
            Self::QueueAndRun => tr("Queue and run"),
            Self::WaitUntilStale => tr("Wait 30 min, then digest"),
            Self::DropWhilePaused => tr("Skip while paused"),
        }
    }
}
