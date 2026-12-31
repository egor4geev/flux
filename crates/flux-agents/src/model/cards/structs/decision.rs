/// How the user let a call go, as the conversation remembers it: "Allowed · cargo update".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decision {
    pub(crate) allowed: bool,
    /// What it was about: a command, a file, the configuration that would run.
    pub(crate) subject: String,
    /// What was remembered with it, or why it was refused.
    pub(crate) note: Option<String>,
    /// About running or debugging: the step says what, so the words are about whether it ran.
    pub(crate) runs: bool,
}
