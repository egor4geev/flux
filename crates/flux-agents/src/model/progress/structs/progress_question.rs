use crate::model::progress::ProgressOption;

/// The single highest-priority question surfaced in the progress strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressQuestion {
    pub id: String,
    pub text: String,
    pub options: Vec<ProgressOption>,
    /// Whether the user can also type a custom answer in the composer ("Your answer…").
    pub allows_custom_answer: bool,
    /// True when backed by `Session::pending` (answered through the shared `cards` path).
    pub from_session: bool,
}
