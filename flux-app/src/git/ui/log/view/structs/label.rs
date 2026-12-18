use flux_git::RefKind;
use gpui::SharedString;

/// A branch or tag label on a commit.
#[derive(Debug, Clone)]
pub(in crate::git::ui::log::view) struct Label {
    pub(in crate::git::ui::log::view) name: SharedString,
    pub(in crate::git::ui::log::view) kind: RefKind,
    pub(in crate::git::ui::log::view) current: bool,
}
