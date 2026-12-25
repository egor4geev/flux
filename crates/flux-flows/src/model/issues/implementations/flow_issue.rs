use crate::model::issues::{FlowIssue, FlowIssueKind};
use flux_base::i18n::{tr, trf};

impl FlowIssue {
    /// The issue in the user's language.
    pub(crate) fn text(&self) -> String {
        match &self.kind {
            FlowIssueKind::NoTrigger => tr("No trigger: nothing starts the flow"),
            FlowIssueKind::NotConnected => tr("The block isn't connected to anything"),
            FlowIssueKind::PluginOff(name) => return trf("The plugin “{0}” is off", &[name]),
            FlowIssueKind::BadCron => tr("The cron expression is not valid"),
            FlowIssueKind::BadInterval => tr("The interval must be from 1 minute to 7 days"),
            FlowIssueKind::NoPrompt => tr("No prompt for the agent"),
            FlowIssueKind::NoWorktreeAbove => tr("Needs a “Git worktree” block above"),
            FlowIssueKind::NoAgents => tr("No agent is chosen"),
            FlowIssueKind::NoCommand => tr("No command is set"),
            FlowIssueKind::NoProjectGroup => tr("No project group is chosen"),
            FlowIssueKind::EmptyField(field) => {
                return trf("The field “{0}” is empty", &[field]);
            }
            FlowIssueKind::NoApprovalAbove => tr("No approval block above"),
        }
        .to_string()
    }

    /// Whether a run can't get anywhere until this is fixed. The rest only hint: a flow with them
    /// may still be turned on.
    pub(crate) fn blocks_start(&self) -> bool {
        matches!(
            self.kind,
            FlowIssueKind::NoTrigger
                | FlowIssueKind::BadCron
                | FlowIssueKind::BadInterval
                | FlowIssueKind::NoPrompt
                | FlowIssueKind::NoAgents
                | FlowIssueKind::NoCommand
        )
    }
}
