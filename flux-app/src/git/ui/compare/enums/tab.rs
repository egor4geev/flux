#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::git::ui::compare) enum Tab {
    Commits,
    Files,
}
