/// A deleted branch: what it takes to restore it, and its upstream (to offer deleting that too).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedBranch {
    pub name: String,
    pub oid: String,
    pub upstream: Option<String>,
}
