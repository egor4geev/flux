use super::super::VariablePath;
use crate::{ScopeKind, Variable, VariablesRef};
/// One visible row in the selected frame, including scopes and pagination controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableRow {
    /// Stable selection and expansion key.
    pub path: VariablePath,
    /// Display name. Pagination controls have an empty name.
    pub name: String,
    /// Present for a scope header.
    pub scope: Option<ScopeKind>,
    /// Present for a value row.
    pub variable: Option<Variable>,
    /// Whether children are visible or loading.
    pub expanded: bool,
    /// Value changed since the last stop in this frame.
    pub changed: bool,
    /// Still showing data from the preceding stop.
    pub stale: bool,
    /// A failed request for children.
    pub error: Option<String>,
    /// Offset to request when this row is activated.
    pub more: Option<usize>,
    pub(in crate::model::state) reference: Option<VariablesRef>,
}
