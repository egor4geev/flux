/// Scope and variable names, each paired with its zero-based occurrence among siblings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct VariablePath(pub Vec<(String, usize)>);
