use image::RgbImage;

/// One decoded RGB video frame returned by the platform backend.
pub(crate) struct RawFrame {
    pub timestamp_ms: u32,
    pub image: RgbImage,
}
