use crate::git::branch_dialogs::Done;
use crate::plugins::services::git::Waiting;

impl Waiting {
    /// The flow takes over the wait.
    pub(in crate::plugins::services::git) fn into_flow(self) -> Done {
        self.done
    }

    /// The call ends before any flow starts.
    pub(in crate::plugins::services::git) fn finish_now(self, result: Result<(), String>) {
        self.done.finish(result)
    }
}
