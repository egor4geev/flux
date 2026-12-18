use crate::editor::model::lsp::store::Status;

impl Status {
    /// Opening a document the server serves starts it again: it stopped, failed to install, or
    /// couldn't be installed (Go may be there by now).
    pub(in crate::editor::model::lsp::store) fn retried_on_open(&self) -> bool {
        matches!(
            self,
            Status::Failed(_)
                | Status::InstallFailed(_)
                | Status::CannotInstall(_)
                | Status::NotInstalled
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_and_uninstallable_servers_are_retried_on_open() {
        assert!(Status::Failed("exit".into()).retried_on_open());
        assert!(Status::InstallFailed("offline".into()).retried_on_open());
        assert!(Status::CannotInstall("needs Go".into()).retried_on_open());
        assert!(!Status::Running.retried_on_open());
        assert!(!Status::Installing(None).retried_on_open());
        assert!(!Status::Unavailable.retried_on_open());
        // Stopped by the user: only the popup starts it.
        assert!(!Status::Stopped.retried_on_open());
    }
}
