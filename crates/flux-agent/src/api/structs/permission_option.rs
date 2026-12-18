use crate::PermissionOptionKind;

/// An explicit permission choice offered by an ACP agent (`session/request_permission.options`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionOption {
    pub option_id: String,
    pub name: String,
    pub kind: PermissionOptionKind,
}
