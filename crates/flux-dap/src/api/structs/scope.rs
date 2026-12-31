use super::super::enums::scope_kind::ScopeKind;
use super::variables_ref::VariablesRef;

/// A group of variables of a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    /// The adapter's name for it.
    pub name: String,
    pub kind: ScopeKind,
    pub variables: VariablesRef,
    /// There are many, or they take time to get: only when the user opens it.
    pub costly: bool,
}
