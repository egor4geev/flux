/// Leaf operator offered in the Guard condition editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::flows) enum ConditionOpChoice {
    Contains,
    Equals,
    NotEquals,
    In,
    Exists,
}
