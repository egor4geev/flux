use flux_agent::shell::ShellCommand;
use gpui::Task;

/// A `!` command: its process and what it printed, for the agent.
pub(in crate::agents::model::session) struct ShellRun {
    pub(in crate::agents::model::session) command: String,
    pub(in crate::agents::model::session) process: Option<ShellCommand>,
    pub(in crate::agents::model::session) stdout: String,
    pub(in crate::agents::model::session) stderr: String,
    pub(in crate::agents::model::session) exit_code: Option<i32>,
    pub(in crate::agents::model::session) stopped: bool,
    pub(in crate::agents::model::session) ended: bool,
    pub(in crate::agents::model::session) answer: bool,
    pub(in crate::agents::model::session) _pump: Option<Task<()>>,
}
