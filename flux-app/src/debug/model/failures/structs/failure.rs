use crate::debug::model::failures::WayOut;

/// What is said when a session hasn't started, or has ended before its time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    /// What has happened, in a few words.
    pub(crate) title: String,
    /// What to do about it.
    pub(crate) advice: String,
    /// What the debugger, the installer or the file has said: as it is, in their language.
    pub(crate) words: Option<String>,
    /// The buttons; the first one is the main.
    pub(crate) ways: &'static [WayOut],
}
