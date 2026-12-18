use crate::plugins::ui::conversation::media::{Sightings, Want};

impl Sightings {
    pub(in crate::plugins::ui::conversation::media) fn want(&self, key: &str, want: Want) {
        let order = self.next.get();
        self.next.set(order + 1);
        self.wants
            .borrow_mut()
            .insert(key.to_string(), (order, want));
    }

    /// Records where a key is in this frame; true — it came on screen or left it.
    pub(in crate::plugins::ui::conversation::media) fn record(
        &self,
        key: &str,
        on_screen: bool,
    ) -> bool {
        let frame = self.frame.get();
        let before = self
            .seen
            .borrow_mut()
            .insert(key.to_string(), (frame, on_screen));
        let was = before.is_some_and(|(at, on)| on && at + 1 >= frame);
        was != on_screen
    }

    /// On screen in the frame before this one.
    pub(in crate::plugins::ui::conversation::media) fn on_screen(
        &self,
        key: &str,
        frame: u64,
    ) -> bool {
        self.seen
            .borrow()
            .get(key)
            .is_some_and(|(at, on)| *on && *at == frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_media_element_is_on_screen_as_of_the_frame_before() {
        let sightings = Sightings::default();
        sightings.frame.set(1);
        assert!(sightings.record("a", true), "came on screen");
        assert!(!sightings.record("b", false), "never was");
        sightings.frame.set(2);
        assert!(sightings.on_screen("a", 1));
        assert!(!sightings.record("a", true), "still there");
        sightings.frame.set(3);
        assert!(sightings.record("a", false), "left");
        // Not drawn for a frame: it counts as gone.
        sightings.frame.set(5);
        assert!(sightings.record("a", true));
    }
}
