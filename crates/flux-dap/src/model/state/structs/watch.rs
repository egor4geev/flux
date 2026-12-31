use crate::Evaluation;
/// An expression and its most recent result in the selected frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    /// Source as entered.
    pub expression: String,
    /// Pending before the first result.
    pub result: Option<Result<Evaluation, String>>,
    /// The value still belongs to the previous stop.
    pub stale: bool,
}
