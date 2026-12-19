use std::collections::HashMap;

use crate::plugins::model::conversation::media::{Sightings, Want};

/// Videos without sound playing at once in a conversation (GIFs, round messages): the others
/// show their poster.
pub(in crate::plugins::model::conversation::media) const MAX_VIDEOS: usize = 4;

/// Animations playing at once in a conversation: the others stay on their first frame.
pub(in crate::plugins::model::conversation::media) const MAX_ANIMATIONS: usize = 6;

/// Applies playback limits in panel and feed order at the start of a frame.
pub(in crate::plugins) fn select_players(
    mut wanted: Vec<(u64, String, Want)>,
) -> HashMap<String, Want> {
    // The field's panel is over the feed: its items play first.
    wanted.sort_by_key(|(order, key, _)| (!key.starts_with("panel/"), *order));
    let (mut videos, mut animations) = (0, 0);
    let mut keep: HashMap<String, Want> = HashMap::new();
    for (_, key, want) in wanted {
        let room = match &want {
            Want::Video { loud: true, .. } => true,
            Want::Video { .. } => {
                videos += 1;
                videos <= MAX_VIDEOS
            }
            Want::Animation { .. } => {
                animations += 1;
                animations <= MAX_ANIMATIONS
            }
        };
        if room {
            keep.insert(key, want);
        }
    }
    keep
}

impl Sightings {
    pub(in crate::plugins) fn want(&self, key: &str, want: Want) {
        let order = self.next.get();
        self.next.set(order + 1);
        self.wants
            .borrow_mut()
            .insert(key.to_string(), (order, want));
    }

    /// Records where a key is in this frame; true — it came on screen or left it.
    pub(in crate::plugins) fn record(&self, key: &str, on_screen: bool) -> bool {
        let frame = self.frame.get();
        let before = self
            .seen
            .borrow_mut()
            .insert(key.to_string(), (frame, on_screen));
        let was = before.is_some_and(|(at, on)| on && at + 1 >= frame);
        was != on_screen
    }

    /// On screen in the frame before this one.
    pub(in crate::plugins) fn on_screen(&self, key: &str, frame: u64) -> bool {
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

    #[test]
    fn panel_items_take_priority_and_loud_video_has_its_own_slot() {
        let video = Want::Video {
            path: "video".into(),
            loud: false,
        };
        let animation = Want::Animation {
            path: "sticker".into(),
            looped: true,
        };
        let mut wanted = Vec::new();
        for order in 0..7 {
            wanted.push((order, format!("video/{order}"), video.clone()));
            wanted.push((order, format!("sticker/{order}"), animation.clone()));
        }
        wanted.push((7, "panel/video".into(), video));
        wanted.push((
            8,
            "round".into(),
            Want::Video {
                path: "round".into(),
                loud: true,
            },
        ));
        let keep = select_players(wanted);
        assert_eq!(keep.len(), MAX_VIDEOS + MAX_ANIMATIONS + 1);
        assert!(keep.contains_key("panel/video") && keep.contains_key("round"));
        assert!(keep.contains_key("video/2") && !keep.contains_key("video/3"));
        assert!(keep.contains_key("sticker/5") && !keep.contains_key("sticker/6"));
    }
}
