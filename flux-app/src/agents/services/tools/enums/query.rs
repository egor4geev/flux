// --- Navigation ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents::services::tools) enum Query {
    Definition,
    Usages,
    Info,
}
