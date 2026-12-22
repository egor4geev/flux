/// Whether the inline folder editor is creating a new folder or renaming an existing one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui::console) enum FolderEditKind {
    New,
    Rename(String),
}
