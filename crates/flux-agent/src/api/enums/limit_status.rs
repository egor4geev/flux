#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum LimitStatus {
    #[default]
    Allowed,
    /// Close to a limit.
    Warning,
    /// A limit is reached: requests fail until it resets.
    Rejected,
}
