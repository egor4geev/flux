/// A compiled JPEG storyboard collage of frames extracted from a video.
#[derive(Debug, Clone)]
pub struct Storyboard {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    pub duration_ms: u32,
    pub timestamps_ms: Vec<u32>,
}
