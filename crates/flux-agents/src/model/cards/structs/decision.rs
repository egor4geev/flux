/// How the user let a call go, as the conversation remembers it: "Allowed · cargo update".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decision {
    pub(crate) allowed: bool,
    /// What it was about: a command, a file.
    pub(crate) subject: String,
    /// What was remembered with it, or why it was refused.
    pub(crate) note: Option<String>,
}
