use crate::app::services::memory_report::report::OwnerKind;

/// The processes of one owner (or of nobody known: `kind` is `None`, the label is the program).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildGroup {
    pub kind: Option<OwnerKind>,
    pub label: String,
    pub processes: usize,
    pub bytes: u64,
}
