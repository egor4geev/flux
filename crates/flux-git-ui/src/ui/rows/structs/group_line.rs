use gpui::{AnyElement, SharedString};

/// A node of a list: a group ("Changes 3"), a repository, a folder.
pub(crate) struct GroupLine {
    pub(crate) name: SharedString,
    /// The number after the name.
    pub(crate) count: Option<usize>,
    /// Quiet words after the name: a repository's branch.
    pub(crate) detail: Option<SharedString>,
    /// A group's name is bold, a folder's isn't.
    pub(crate) strong: bool,
    pub(crate) icon: Option<AnyElement>,
    /// 0 — closed, 1 — open, in between it turns.
    pub(crate) openness: f32,
    pub(crate) check: Option<AnyElement>,
    pub(crate) indent: usize,
}
