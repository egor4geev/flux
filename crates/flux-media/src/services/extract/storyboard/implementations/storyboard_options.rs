use crate::services::extract::storyboard::StoryboardOptions;

impl Default for StoryboardOptions {
    fn default() -> Self {
        Self {
            max_frames: 9,
            interval_secs: 2.5,
            tile_size: 320,
            jpeg_quality: 82,
        }
    }
}

impl StoryboardOptions {
    pub(in crate::services::extract::storyboard) fn sanitized(self) -> Self {
        Self {
            max_frames: self.max_frames.clamp(1, 16),
            interval_secs: if self.interval_secs.is_finite() {
                self.interval_secs.clamp(0.5, 60.0)
            } else {
                2.5
            },
            tile_size: self.tile_size.clamp(128, 512),
            jpeg_quality: self.jpeg_quality.clamp(40, 95),
        }
    }
}
