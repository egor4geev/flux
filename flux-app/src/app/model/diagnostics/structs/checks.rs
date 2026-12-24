/// What Check Everything asked and heard by itself; the rest is known to the stores.
#[derive(Debug, Default)]
pub(crate) struct Checks {
    /// Counts the rounds: an answer of an earlier one is dropped.
    pub(in crate::app::model::diagnostics) round: u64,
    pub(in crate::app::model::diagnostics) asking_git: bool,
    /// `git --version`: "2.51.0", or why it doesn't run.
    pub(in crate::app::model::diagnostics) git: Option<Result<String, String>>,
}
