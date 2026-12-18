use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_media::MediaError;
use flux_media::fxa::Animation;
use gpui::App;

use crate::media::image_memory::Tally;
use crate::plugins::ui::conversation::media::{Playing, picture};

/// The shortest step of the frames' timer: a broken file's rate can't spin it.
pub(in crate::plugins::ui::conversation::media) const MIN_TICK: Duration =
    Duration::from_millis(16);

impl Playing {
    pub(in crate::plugins::ui::conversation::media) fn open(
        path: &Path,
        looped: bool,
        cx: &App,
    ) -> Result<Self, MediaError> {
        let mut playing = Playing::first(path, looped)?;
        playing.go_on(0, Instant::now(), cx);
        Ok(playing)
    }

    /// The player with its first frame: read and decompressed here, on the window's thread (one
    /// LZ4 block, well under a millisecond), so the frame that starts it draws the animation — not
    /// the still picture under it, which may not be decoded (an empty box, a blink).
    fn first(path: &Path, looped: bool) -> Result<Self, MediaError> {
        let animation = Animation::open(path)?;
        let mut pixels = Vec::new();
        animation.read_frame(0, &mut pixels)?;
        let image = picture(&animation, pixels)
            .ok_or_else(|| MediaError::Format("FXA: a frame of the wrong size".into()))?;
        Ok(Playing {
            path: path.to_path_buf(),
            animation: Arc::new(animation),
            looped,
            image: Some(image),
            due: Instant::now(),
            next: Arc::default(),
            done: false,
            stride: 1,
        })
    }

    /// Reads and decompresses frame `index` on the background executor.
    fn read(&mut self, index: u32, cx: &App) {
        let (animation, next) = (self.animation.clone(), self.next.clone());
        cx.background_executor()
            .spawn(async move {
                let mut pixels = Vec::new();
                let read = animation
                    .read_frame(index, &mut pixels)
                    .map(|()| (index, pixels))
                    .map_err(|error| log::warn!("animation frame {index}: {error}"));
                *next.lock().unwrap() = Some(read);
            })
            .detach();
    }

    /// The next frame takes its place when its time has come and it is read (the one after it
    /// is read then); true — the picture changed.
    pub(in crate::plugins::ui::conversation::media) fn advance(
        &mut self,
        now: Instant,
        cx: &mut App,
    ) -> bool {
        if self.done || now < self.due {
            return false;
        }
        let Some(read) = self.next.lock().unwrap().take() else {
            return false;
        };
        let Some((index, image)) = read
            .ok()
            .and_then(|(index, pixels)| Some((index, picture(&self.animation, pixels)?)))
        else {
            self.done = true;
            return false;
        };
        if let Some(old) = self.image.replace(image) {
            cx.drop_image(old, None);
        }
        self.go_on(index, now, cx);
        true
    }

    /// Frame `index` is shown from `now`: the next one is due a step later and is read now (none
    /// after the last of one played once).
    fn go_on(&mut self, index: u32, now: Instant, cx: &App) {
        let step = self.step();
        // Behind by more than a frame (a busy moment, a frozen player going on): the clock
        // starts again from now.
        self.due = match now.saturating_duration_since(self.due) > step {
            true => now + step,
            false => self.due + step,
        };
        let last = self.animation.frame_count() - 1;
        if index >= last && !self.looped {
            self.done = true;
        } else {
            let next = match self.looped {
                true => (index + self.stride) % (last + 1),
                false => (index + self.stride).min(last),
            };
            self.read(next, cx);
        }
    }

    /// How long a shown frame stays: the file's frame, times the stride.
    pub(in crate::plugins::ui::conversation::media) fn step(&self) -> Duration {
        self.animation.frame_duration().max(MIN_TICK) * self.stride
    }

    /// The frame shown, and the next one read ahead (part of the same picture).
    pub(in crate::plugins::ui::conversation::media) fn count_images(&self, tally: &mut Tally) {
        if let Some(image) = &self.image {
            tally.image(image);
        }
        // The reading thread holds the lock for a moment: not waited for.
        if let Ok(next) = self.next.try_lock()
            && let Some(Ok((_, pixels))) = next.as_ref()
        {
            tally.pixels(pixels.len() as u64);
        }
    }

    pub(in crate::plugins::ui::conversation::media) fn release(self, cx: &mut App) {
        if let Some(image) = self.image {
            cx.drop_image(image, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::ui::conversation::media::{Media, Want};
    use gpui::size;
    use std::path::PathBuf;

    /// An FXA file of `frames` frames, 4×2 pixels, in a fresh folder of the temporary one.
    fn animation_file(name: &str, frames: u8) -> PathBuf {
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
    fn animations_out_of_sight_freeze_on_their_frames() {
        let path = animation_file("frozen", 3);
        let mut media = Media::new("flux.fluxgram".into());
        media
            .animations
            .insert("m1/0".into(), Playing::first(&path, true).unwrap());
        assert_eq!(media.animations_step(), Some(Duration::from_millis(40)));
        media.in_sight = false;
        assert_eq!(media.animations_step(), None, "no ticks");
        assert!(media.animations["m1/0"].image.is_some(), "the frame stays");
        // What is on screen keeps its player out of sight: an animation, not a video.
        media.sightings.frame.set(1);
        media.sightings.record("m1/0", true);
        let animation = Want::Animation {
            path: path.clone(),
            looped: true,
        };
        let video = Want::Video {
            path: path.clone(),
            loud: false,
        };
        assert!(media.plays("m1/0", &animation, 1));
        assert!(!media.plays("m1/0", &video, 1));
        assert!(!media.plays("m2/0", &animation, 1), "not on screen");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn a_removed_messages_animations_wait_for_its_successor() {
        let path = animation_file("orphans", 2);
        let mut media = Media::new("flux.fluxgram".into());
        for key in ["m1/0", "m1/2", "m10/0"] {
            let playing = Playing::first(&path, false).unwrap();
            media.animations.insert(key.into(), playing);
        }
        media.message_removed("m1");
        assert_eq!(media.orphans.len(), 2);
        assert_eq!(media.animations.keys().collect::<Vec<_>>(), vec!["m10/0"]);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn the_frames_playing_count_with_the_ones_read_ahead() {
        let path = animation_file("count", 3);
        let mut media = Media::new("flux.fluxgram".into());
        let playing = Playing::first(&path, true).unwrap();
        *playing.next.lock().unwrap() = Some(Ok((1, vec![0; 32])));
        media.animations.insert("m1/0".into(), playing);
        let orphan = Playing::first(&path, false).unwrap();
        media.orphans.push((1, orphan));
        let mut tally = Tally::default();
        media.count_images(&mut tally);
        let facts = tally
            .facts(crate::media::image_memory::ImageCache::PluginMedia)
            .unwrap();
        // Two first frames of 4×2 pixels and one frame read ahead.
        assert_eq!((facts.images, facts.bytes), (2, 32 + 32 + 32));
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
