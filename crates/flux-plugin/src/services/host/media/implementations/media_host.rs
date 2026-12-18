//! The `media` interface (API 0.10).

use std::time::Instant;

use flux_media::extract::{self, StoryboardOptions};

use crate::api::bindings::flux::plugin::media;
use crate::runtime::State;
use crate::services::host::media::allowed_media_path;

impl media::Host for State {
    fn decode_audio_16k(&mut self, path: String) -> Result<media::DecodedAudio, String> {
        let started = Instant::now();
        let result = allowed_media_path(self, &path).and_then(|canonical| {
            extract::decode_audio_16k(&canonical)
                .map(|audio| media::DecodedAudio {
                    pcm_le: audio.pcm_le_bytes(),
                    sample_rate: audio.sample_rate,
                    duration_ms: audio.duration_ms,
                })
                .map_err(|err| err.to_string())
        });
        self.host.waited += started.elapsed();
        result
    }

    fn video_storyboard(
        &mut self,
        path: String,
        options: media::StoryboardOptions,
    ) -> Result<media::Storyboard, String> {
        let started = Instant::now();
        let opts = StoryboardOptions {
            max_frames: options.max_frames,
            interval_secs: options.interval_secs,
            tile_size: options.tile_size,
            jpeg_quality: options.jpeg_quality,
        };
        let result = allowed_media_path(self, &path).and_then(|canonical| {
            extract::video_storyboard(&canonical, opts)
                .map(|board| media::Storyboard {
                    jpeg: board.jpeg,
                    width: board.width,
                    height: board.height,
                    frame_count: board.frame_count,
                    duration_ms: board.duration_ms,
                    timestamps_ms: board.timestamps_ms,
                })
                .map_err(|err| err.to_string())
        });
        self.host.waited += started.elapsed();
        result
    }

    fn prepare_image(
        &mut self,
        path: String,
        max_dim: u32,
        jpeg_quality: u8,
    ) -> Result<media::PreparedImage, String> {
        let started = Instant::now();
        let result = allowed_media_path(self, &path).and_then(|canonical| {
            extract::prepare_image(&canonical, max_dim, jpeg_quality)
                .map(|img| media::PreparedImage {
                    data: img.data,
                    media_type: img.media_type,
                    width: img.width,
                    height: img.height,
                })
                .map_err(|err| err.to_string())
        });
        self.host.waited += started.elapsed();
        result
    }
}
