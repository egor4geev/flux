use flux_agent::shell::ShellCommand;
use gpui::Task;

/// A `!` command: its process and what it printed, for the agent.
pub(in crate::model::session) struct ShellRun {
    pub(in crate::model::session) command: String,
    pub(in crate::model::session) process: Option<ShellCommand>,
    pub(in crate::model::session) stdout: String,
    pub(in crate::model::session) stderr: String,
    pub(in crate::model::session) exit_code: Option<i32>,
    pub(in crate::model::session) stopped: bool,
    pub(in crate::model::session) ended: bool,
    pub(in crate::model::session) answer: bool,
    pub(in crate::model::session) _pump: Option<Task<()>>,
}
