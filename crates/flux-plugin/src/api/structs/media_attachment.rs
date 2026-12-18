//! An ephemeral image attachment carried in RAM on a trigger event (API 0.10).

/// An ephemeral image attachment carried in RAM on a trigger event (API 0.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAttachment {
    /// MIME type: `"image/jpeg"`, `"image/png"`, `"image/webp"`, `"image/gif"`.
    pub media_type: String,
    pub data: Vec<u8>,
    pub caption: Option<String>,
}
