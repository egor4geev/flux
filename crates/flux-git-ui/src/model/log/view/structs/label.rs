use flux_git::RefKind;
use gpui::SharedString;

/// A branch or tag label on a commit.
#[derive(Debug, Clone)]
pub(crate) struct Label {
    pub(crate) name: SharedString,
    pub(crate) kind: RefKind,
    pub(crate) current: bool,
}
