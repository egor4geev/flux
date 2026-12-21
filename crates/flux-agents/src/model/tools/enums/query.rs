// --- Navigation ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    Definition,
    Usages,
    Info,
}
