/// Semantic callout kind (`> [!note]`, `> [!tip]`, `> [!important]`, `> [!warning]`,
/// `> [!caution]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}
