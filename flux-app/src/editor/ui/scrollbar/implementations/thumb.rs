use crate::editor::ui::scrollbar::{MIN_THUMB, Thumb};

impl Thumb {
    /// A view `viewport` long over content `max_scroll + viewport` long, scrolled by `scroll`;
    /// `None` when there is nothing to scroll.
    pub(in crate::editor::ui::scrollbar) fn new(
        track_start: f32,
        track_len: f32,
        viewport: f32,
        max_scroll: f32,
        scroll: f32,
    ) -> Option<Self> {
        if max_scroll <= 0. || track_len <= 0. || viewport <= 0. {
            return None;
        }
        let len = (track_len * viewport / (max_scroll + viewport))
            .max(MIN_THUMB.min(track_len))
            .min(track_len);
        let ratio = (scroll / max_scroll).clamp(0., 1.);
        Some(Self {
            track_start,
            track_len,
            start: track_start + (track_len - len) * ratio,
            len,
            max_scroll,
        })
    }

    pub(in crate::editor::ui::scrollbar) fn contains(&self, at: f32) -> bool {
        at >= self.start && at <= self.start + self.len
    }

    /// The scroll that puts the thumb's start at `start`.
    pub(in crate::editor::ui::scrollbar) fn scroll_for(&self, start: f32) -> f32 {
        let room = self.track_len - self.len;
        if room <= 0. {
            return 0.;
        }
        ((start - self.track_start) / room).clamp(0., 1.) * self.max_scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbs_follow_the_scroll_and_drags_map_back() {
        // A 600 px view of content scrollable by 2400 px on a 300 px track: the thumb is a fifth.
        let thumb = Thumb::new(10., 300., 600., 2400., 0.).unwrap();
        assert_eq!(thumb.len, 60.);
        assert_eq!(thumb.start, 10.);
        let middle = Thumb::new(10., 300., 600., 2400., 1200.).unwrap();
        assert_eq!(middle.start, 10. + 120.);
        let end = Thumb::new(10., 300., 600., 2400., 2400.).unwrap();
        assert_eq!(end.start + end.len, 310.);
        // Dragging the thumb's start back gives the scroll; past the ends — clamped.
        assert_eq!(middle.scroll_for(130.), 1200.);
        assert_eq!(middle.scroll_for(-50.), 0.);
        assert_eq!(middle.scroll_for(1000.), 2400.);
        // Nothing to scroll — no thumb.
        assert_eq!(Thumb::new(0., 300., 600., 0., 0.), None);
    }
}
