//! A question of a session to the user.

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteQuestion {
    pub question: String,
    /// A short label (up to 12 characters).
    pub header: String,
    /// By (label, description).
    pub options: Vec<(String, String)>,
    pub multi_select: bool,
}
