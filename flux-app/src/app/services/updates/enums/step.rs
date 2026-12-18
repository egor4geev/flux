/// A step of a download, sent from its thread.
pub(in crate::app::services::updates) enum Step {
    Progress(u64, u64),
    Preparing,
}
