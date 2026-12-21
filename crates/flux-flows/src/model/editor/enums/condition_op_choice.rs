/// Leaf operator offered in the Guard condition editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConditionOpChoice {
    Contains,
    Equals,
    NotEquals,
    In,
    Exists,
}
