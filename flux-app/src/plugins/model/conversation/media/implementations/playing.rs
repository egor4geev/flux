use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_media::MediaError;
use gpui::App;

use crate::media::image_memory::Tally;
use crate::plugins::model::conversation::media::{Playing, picture};
use crate::plugins::services::conversation::media::{first_frame, read_frame};

/// The shortest step of the frames' timer: a broken file's rate can't spin it.
pub(in crate::plugins) const MIN_TICK: Duration = Duration::from_millis(16);

/// From this many animations playing at once, each shows every other frame.
pub(in crate::plugins) const CROWD: usize = 3;

impl Playing {
    pub(in crate::plugins) fn open(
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
    pub(in crate::plugins) fn first(path: &Path, looped: bool) -> Result<Self, MediaError> {
        let (animation, pixels) = first_frame(path)?;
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
                read_frame(animation, index, next);
            })
            .detach();
    }

    /// The next frame takes its place when its time has come and it is read (the one after it
    /// is read then); true — the picture changed.
    pub(in crate::plugins) fn advance(&mut self, now: Instant, cx: &mut App) -> bool {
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
    pub(in crate::plugins) fn step(&self) -> Duration {
        self.animation.frame_duration().max(MIN_TICK) * self.stride
    }

    /// The frame shown, and the next one read ahead (part of the same picture).
    pub(in crate::plugins) fn count_images(&self, tally: &mut Tally) {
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

    pub(in crate::plugins) fn release(self, cx: &mut App) {
        if let Some(image) = self.image {
            cx.drop_image(image, None);
        }
    }
}
