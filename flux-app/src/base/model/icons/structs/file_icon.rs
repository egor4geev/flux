use gpui::Hsla;

use crate::base::model::icons::IconSource;

/// Icon and color for a file or directory.
#[derive(Clone, Debug, PartialEq)]
pub struct FileIcon {
    pub source: IconSource,
    /// The color of the file type: the icon's (unless it is multicolor), and the tints that go with
    /// the file (a tab's badge).
    pub color: Hsla,
    /// The SVG has colors of its own (a full-color set of icons): drawn as an image, not as a mask.
    pub multicolor: bool,
}
