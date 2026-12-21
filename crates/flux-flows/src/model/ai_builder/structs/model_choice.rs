/// A model an agent offers to Agent blocks: its id, display name and effort ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelChoice {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
}
