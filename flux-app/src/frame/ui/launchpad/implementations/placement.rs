//! Where a dragged button lands, and which buttons a side shows.

use crate::base::settings::{ToolLayout, ToolZone};
use crate::frame::ui::launchpad::{DropPlace, StripShape};

/// The zones of a side: its top and its bottom.
pub(in crate::frame::ui) fn zones(right: bool) -> (ToolZone, ToolZone) {
    if right {
        (ToolZone::RightTop, ToolZone::RightBottom)
    } else {
        (ToolZone::LeftTop, ToolZone::LeftBottom)
    }
}

/// How high all there is in a strip is: its `room`, or more when so many `buttons` don't fit there.
/// The scrolling isn't asked: it counts the marker of the drop, too, and the marker stands by this
/// height.
pub(in crate::frame::ui::launchpad) fn strip_height(
    room: f32,
    buttons: usize,
    inset: f32,
    pitch: f32,
) -> f32 {
    room.max(2. * inset + buttons as f32 * pitch)
}

/// Where a button held at `y` of a strip would land: between the nearest two, at the end the
/// pointer is closer to.
pub(in crate::frame::ui) fn drop_place(y: f32, shape: StripShape, right: bool) -> DropPlace {
    let (top, bottom) = zones(right);
    let top_end = shape.inset + shape.top as f32 * shape.pitch;
    let bottom_start = shape.height - shape.inset - shape.bottom as f32 * shape.pitch;
    let among =
        |from: f32, count: usize| (((y - from) / shape.pitch).round().max(0.) as usize).min(count);
    if y < (top_end + bottom_start) / 2. {
        DropPlace {
            zone: top,
            index: among(shape.inset, shape.top),
        }
    } else {
        DropPlace {
            zone: bottom,
            index: among(bottom_start, shape.bottom),
        }
    }
}

/// The button the dragged one goes before: the one at `index` of those `shown` — not itself, when
/// it is dropped where it was. `None` — to the end.
pub(in crate::frame::ui) fn before<'a>(
    shown: &'a [String],
    index: usize,
    dragged: &str,
) -> Option<&'a str> {
    shown
        .iter()
        .skip(index)
        .map(String::as_str)
        .find(|id| *id != dragged)
}

/// Where a tool comes back to from the "…" menu: where it stands by default — at the top of the
/// left side, when that is nowhere.
pub(in crate::frame::ui::launchpad) fn pinned_zone(default: ToolZone) -> ToolZone {
    match default {
        ToolZone::Hidden => ToolZone::LeftTop,
        zone => zone,
    }
}

/// The button a tool coming back to its default zone goes before: the next one of those standing there
/// by default. `None` — to the end.
pub fn home<'a>(
    id: &str,
    available: &'a [(String, ToolZone)],
    shown: &[String],
) -> Option<&'a str> {
    let at = available.iter().position(|(known, _)| known == id)?;
    let zone = available[at].1;
    available[at + 1..]
        .iter()
        .filter(|(_, default)| *default == zone)
        .map(|(known, _)| known.as_str())
        .find(|known| shown.iter().any(|shown| shown == known))
}

/// Whether a side has a button. One without any takes no room.
pub(in crate::frame::ui::launchpad) fn has_buttons(
    layout: &ToolLayout,
    available: &[(String, ToolZone)],
    right: bool,
) -> bool {
    let (top, bottom) = zones(right);
    [top, bottom]
        .into_iter()
        .any(|zone| !layout.arrange(zone, available).is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: StripShape = StripShape {
        height: 600.,
        inset: 7.,
        pitch: 37.,
        top: 3,
        bottom: 2,
    };

    fn place(zone: ToolZone, index: usize) -> DropPlace {
        DropPlace { zone, index }
    }

    #[test]
    fn a_low_strip_is_as_high_as_its_buttons() {
        assert_eq!(strip_height(500., 8, 7., 37.), 500.);
        assert_eq!(strip_height(200., 8, 7., 37.), 310.);
    }

    #[test]
    fn a_button_lands_between_the_nearest_two() {
        assert_eq!(drop_place(-20., SHAPE, false), place(ToolZone::LeftTop, 0));
        assert_eq!(drop_place(20., SHAPE, false), place(ToolZone::LeftTop, 0));
        assert_eq!(drop_place(50., SHAPE, false), place(ToolZone::LeftTop, 1));
        // Under the last one, down to the middle of the empty part.
        assert_eq!(drop_place(250., SHAPE, false), place(ToolZone::LeftTop, 3));
        assert_eq!(
            drop_place(400., SHAPE, false),
            place(ToolZone::LeftBottom, 0)
        );
        assert_eq!(
            drop_place(558., SHAPE, true),
            place(ToolZone::RightBottom, 1)
        );
        assert_eq!(
            drop_place(640., SHAPE, true),
            place(ToolZone::RightBottom, 2)
        );
    }

    #[test]
    fn an_empty_side_takes_a_button_at_either_end() {
        let empty = StripShape {
            top: 0,
            bottom: 0,
            ..SHAPE
        };
        assert_eq!(drop_place(100., empty, true), place(ToolZone::RightTop, 0));
        assert_eq!(
            drop_place(500., empty, true),
            place(ToolZone::RightBottom, 0)
        );
    }

    #[test]
    fn a_button_dropped_where_it_was_stays() {
        let shown = ["agents", "project", "search"].map(String::from);
        assert_eq!(before(&shown, 1, "agents"), Some("project"));
        assert_eq!(before(&shown, 0, "agents"), Some("project"));
        assert_eq!(before(&shown, 0, "search"), Some("agents"));
        assert_eq!(before(&shown, 2, "search"), None);
        assert_eq!(before(&shown, 3, "agents"), None);
    }

    #[test]
    fn a_tool_comes_back_to_its_own_place() {
        let tools = [
            ("agents", ToolZone::LeftTop),
            ("project", ToolZone::LeftTop),
            ("terminal", ToolZone::Hidden),
            ("commit", ToolZone::LeftTop),
        ]
        .map(|(id, zone)| (id.to_string(), zone));
        let mut layout = ToolLayout::default();
        let default = layout.arrange(ToolZone::LeftTop, &tools);
        for id in ["agents", "project", "commit"] {
            layout.place(id, ToolZone::Hidden, None, &tools);
            let shown = layout.arrange(ToolZone::LeftTop, &tools);
            layout.place(id, ToolZone::LeftTop, home(id, &tools, &shown), &tools);
            assert_eq!(layout.arrange(ToolZone::LeftTop, &tools), default, "{id}");
        }
        assert_eq!(home("gone", &tools, &default), None);
    }

    #[test]
    fn a_side_without_buttons_takes_no_room() {
        let tools = [
            ("agents".to_string(), ToolZone::LeftTop),
            ("terminal".to_string(), ToolZone::Hidden),
        ];
        let mut layout = ToolLayout::default();
        assert!(has_buttons(&layout, &tools, false));
        assert!(!has_buttons(&layout, &tools, true));
        layout.place("agents", ToolZone::RightBottom, None, &tools);
        assert!(!has_buttons(&layout, &tools, false));
        assert!(has_buttons(&layout, &tools, true));
        assert_eq!(pinned_zone(ToolZone::Hidden), ToolZone::LeftTop);
        assert_eq!(pinned_zone(ToolZone::LeftBottom), ToolZone::LeftBottom);
    }
}
