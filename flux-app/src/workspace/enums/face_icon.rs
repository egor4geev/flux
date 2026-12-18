use crate::base::icons::{FileIcon, IconName};

/// The icon of a closed tab's ghost.
pub(in crate::workspace) enum FaceIcon {
    File(FileIcon),
    Glyph(IconName, gpui::Hsla),
    /// A plugin's own icon: the ghost keeps its room.
    Blank,
}
