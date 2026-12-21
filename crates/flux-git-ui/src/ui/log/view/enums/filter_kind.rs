/// A filter whose value is typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterKind {
    User,
    Since,
    Path,
}
