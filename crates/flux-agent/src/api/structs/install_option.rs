/// An install command offered in Welcome / Settings when an agent CLI is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallOption {
    /// Short label: `"Native installer"`, `"Homebrew"`, `"npm"`.
    pub label: String,
    /// Shell command typed into Flux's terminal (never executed without user confirmation).
    pub command: String,
}
