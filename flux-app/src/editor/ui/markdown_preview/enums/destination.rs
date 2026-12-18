use std::path::PathBuf;

// --- Links ---

/// Where a link of the document goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Destination {
    /// The browser.
    Web(String),
    /// A file, opened in Flux; the anchor after `#`, if any.
    File(PathBuf, Option<String>),
    /// A heading of this document.
    Anchor(String),
}
