use gpui::{Hsla, SharedString};

use crate::base::icons::{FileIcon, IconName};

/// The icon of a tab's ghost: closed, or dragged.
pub(in crate::workspace) enum FaceIcon {
    File(FileIcon),
    Glyph(IconName, Hsla),
    /// A plugin's own icon, by its path.
    Path(SharedString, Hsla),
}
