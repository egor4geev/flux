use flux_git::RefKind;
use gpui::SharedString;

/// A branch or tag label on a commit.
#[derive(Debug, Clone)]
pub(in crate::git) struct Label {
    pub(in crate::git) name: SharedString,
    pub(in crate::git) kind: RefKind,
    pub(in crate::git) current: bool,
}
