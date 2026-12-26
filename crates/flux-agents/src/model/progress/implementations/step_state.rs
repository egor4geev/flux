use flux_agent::session::TaskStatus;

use crate::model::progress::StepState;
use flux_base::i18n::tr;

impl StepState {
    /// Localized status word shown on the right of a step row when no custom note is provided.
    pub fn label(self) -> &'static str {
        match self {
            Self::Done => tr("Done"),
            Self::Run => tr("in progress"),
            Self::Bad => tr("failed"),
            Self::Stop => tr("stopped"),
            Self::Next => tr("upcoming"),
        }
    }
}

impl From<TaskStatus> for StepState {
    fn from(status: TaskStatus) -> Self {
        match status {
            TaskStatus::Completed => Self::Done,
            TaskStatus::InProgress => Self::Run,
            TaskStatus::Pending => Self::Next,
        }
    }
}
