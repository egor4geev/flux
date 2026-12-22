use crate::model::session::Status;

impl Status {
    pub fn is_working(&self) -> bool {
        matches!(self, Status::Working { .. } | Status::WaitingForUser)
    }
}
