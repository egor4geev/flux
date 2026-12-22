use crate::TaskStatus;

/// One item in the agent's task checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskItem {
    pub id: String,
    pub subject: String,
    pub active_form: Option<String>,
    pub status: TaskStatus,
}
