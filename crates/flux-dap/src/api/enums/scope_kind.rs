/// What a group of variables is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Locals,
    Arguments,
    /// The processor's.
    Registers,
    Other,
}
