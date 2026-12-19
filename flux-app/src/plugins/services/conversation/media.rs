//! Opening conversation videos and decoding FXA animation frames.
use std::path::Path;
use std::sync::{Arc, Mutex};

use flux_media::MediaError;
use flux_media::fxa::Animation;
use flux_media::video::{VideoOptions, VideoPlayer};

use crate::plugins::model::conversation::media::NextFrame;

/// Opens and starts a feed video on the window thread.
pub(in crate::plugins) fn start_video(
    path: &Path,
    options: VideoOptions,
    loud: bool,
    speed: f32,
    volume: f32,
) -> Result<VideoPlayer, MediaError> {
    VideoPlayer::open(path, options).and_then(|player| {
        if loud {
            player.set_speed(speed);
            player.set_volume(volume);
        }
        player.play()?;
        Ok(player)
    })
}

/// Opens an animation and decodes its first frame on the window thread.
pub(in crate::plugins) fn first_frame(path: &Path) -> Result<(Animation, Vec<u8>), MediaError> {
    let animation = Animation::open(path)?;
    let mut pixels = Vec::new();
    animation.read_frame(0, &mut pixels)?;
    Ok((animation, pixels))
}

/// Decodes and stores the next animation frame on the background executor.
pub(in crate::plugins) fn read_frame(
    animation: Arc<Animation>,
    index: u32,
    next: Arc<Mutex<Option<NextFrame>>>,
) {
    let mut pixels = Vec::new();
    let read = animation
        .read_frame(index, &mut pixels)
        .map(|()| (index, pixels))
        .map_err(|error| log::warn!("animation frame {index}: {error}"));
    *next.lock().unwrap() = Some(read);
}

#[cfg(test)]
pub(in crate::plugins) mod tests {
    use crate::plugins::model::conversation::media::Playing;
    use gpui::size;
    use std::path::PathBuf;
    use std::time::Duration;

    /// An FXA file of `frames` frames, 4×2 pixels, in a fresh folder of the temporary one.
    pub(in crate::plugins) fn animation_file(name: &str, frames: u8) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flux-media-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.fxa");
        let mut writer = flux_media::fxa::Writer::new(&path, 4, 2, Duration::from_millis(40));
        for frame in 0..frames {
            writer.push(&[frame; 32]).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    #[test]
    fn an_animation_has_its_first_frame_as_it_opens() {
        let path = animation_file("first", 3);
        let playing = Playing::first(&path, true).unwrap();
        let image = playing
            .image
            .as_ref()
            .expect("the first frame, not the picture");
        assert_eq!(image.size(0), size(4.into(), 2.into()));
        assert!(!playing.done);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn read_ahead_stores_the_requested_index_and_pixels() {
        let path = animation_file("ahead", 3);
        let (animation, first) = super::first_frame(&path).unwrap();
        assert_eq!(first, vec![0; 32]);
        let next = std::sync::Arc::new(std::sync::Mutex::new(None));
        super::read_frame(std::sync::Arc::new(animation), 2, next.clone());
        assert_eq!(next.lock().unwrap().take(), Some(Ok((2, vec![2; 32]))));
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
