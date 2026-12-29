#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebugAdapterKind {
    Node,
    Python,
    Codelldb,
    Delve,
    Custom,
}
