//! `media` host implementation (API 0.10): offline audio decoding, video storyboard extraction,
//! and image downscaling backed by `flux-media`.
//!
//! Runs synchronously on the plugin's thread (never touches the UI thread) and credits elapsed
//! host decoding time to `HostState::waited` so media decoding doesn't trip the per-call watchdog.
//! Every input path is strictly sandboxed to the plugin's own data directory or installation
//! folder (canonicalized to defeat symlink escapes).

use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use flux_media::extract::{self, StoryboardOptions};

use crate::api::bindings::flux::plugin::media;
use crate::runtime::State;

/// Validates that `raw` is an absolute path inside the plugin's own `data_dir` or plugin folder
/// (with symlinks resolved so a symlink inside `data_dir` can't read arbitrary files on disk).
fn allowed_media_path(state: &State, raw: &str) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err("media: path must be absolute without '..' segments".into());
    }
    let canonical = std::fs::canonicalize(path)
        .map_err(|err| format!("media: cannot open {}: {err}", path.display()))?;
    let mut allowed_roots = Vec::with_capacity(2);
    if let Ok(data_root) = std::fs::canonicalize(&state.host.data_dir) {
        allowed_roots.push(data_root);
    }
    if let Some(dir) = state.host.entry.files.dir()
        && let Ok(plugin_root) = std::fs::canonicalize(dir)
    {
        allowed_roots.push(plugin_root);
    }
    if !allowed_roots.iter().any(|root| canonical.starts_with(root)) {
        return Err(format!(
            "media: {} is outside the plugin's folders",
            path.display()
        ));
    }
    Ok(canonical)
}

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
