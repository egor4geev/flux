// --- Navigation ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents) enum Query {
    Definition,
    Usages,
    Info,
}
