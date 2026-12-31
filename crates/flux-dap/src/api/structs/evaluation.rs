use super::variables_ref::VariablesRef;

/// What an expression came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    pub value: String,
    pub type_name: Option<String>,
    /// The value has parts to look into.
    pub children: Option<VariablesRef>,
    /// Number of indexed children available for paging, when reported.
    pub indexed: Option<usize>,
}
