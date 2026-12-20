use std::path::PathBuf;
use std::sync::Arc;

/// What an image tab shows.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageSource {
    /// A file on disk.
    File(PathBuf),
    /// A picture of the conversation (pasted, attached, returned by a tool): a name for the tab,
    /// its media type ("image/png") and its bytes.
    Bytes {
        name: String,
        media_type: String,
        data: Arc<[u8]>,
    },
}
