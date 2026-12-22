/// A thinking / reasoning effort level offered by an agent or model.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct EffortOption {
    /// Wire identifier (`"low"`, `"medium"`, `"high"`, `"xhigh"`, `"max"`).
    pub id: String,
    /// Display name (`"Low"`, `"Extra"`, `"Max"`).
    pub name: String,
}
