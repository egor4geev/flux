use crate::TaskStatus;

impl TaskStatus {
    pub fn from_wire(status: &str) -> Self {
        match status {
            "in_progress" => TaskStatus::InProgress,
            "completed" | "done" => TaskStatus::Completed,
            _ => TaskStatus::Pending,
        }
    }
}
