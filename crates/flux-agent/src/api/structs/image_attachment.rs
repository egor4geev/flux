#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAttachment {
    /// `"image/png"`, `"image/jpeg"`, `"image/gif"`, `"image/webp"`.
    pub media_type: String,
    /// The encoded bytes: in memory (what the user attaches), or a transcript's picture in the
    /// cache on disk (`picture_store`).
    pub data: crate::picture_store::ImageBytes,
}
