/// `claude auth status`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthStatus {
    pub logged_in: bool,
    /// "claude.ai" (a subscription), "console" (API billing)…
    pub method: Option<String>,
    pub email: Option<String>,
}
