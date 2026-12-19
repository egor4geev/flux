/// Options for [`video_storyboard`](crate::extract::video_storyboard).
#[derive(Debug, Clone, Copy)]
pub struct StoryboardOptions {
    /// Maximum number of frames included in the collage (clamped to `1..=16`).
    pub max_frames: u32,
    /// Target interval between frames in seconds for short videos (clamped to `0.5..=60.0`).
    pub interval_secs: f32,
    /// Width and height of each square tile in pixels (clamped to `128..=512`).
    pub tile_size: u32,
    /// Output JPEG quality (clamped to `40..=95`).
    pub jpeg_quality: u8,
}
