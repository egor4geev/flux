/// One selectable option of a question shown in the progress strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressOption {
    pub label: String,
    pub description: Option<String>,
    pub recommended: bool,
}
