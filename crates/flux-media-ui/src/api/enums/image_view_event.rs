//! Events from the picture tab and popup.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum ImageViewEvent {
    /// Text in the toolbar of an SVG file: the file in its editor tab.
    EditAsText(PathBuf),
}
