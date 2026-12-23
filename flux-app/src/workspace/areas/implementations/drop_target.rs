//! Where a tab dragged over the content of an area would land.

use crate::workspace::areas::TabArea;

/// The part of the content, from its side, where a tab makes a new area.
const EDGE_SHARE: f32 = 0.25;
/// The widest such part, in a wide window.
const EDGE_MAX: f32 = 180.;

/// The area for a tab at `x` of the content of `over`, `width` wide: at its edge, the side area
/// that isn't open yet, if there is `room` for one more; elsewhere this one.
pub(in crate::workspace::areas) fn target(
    over: TabArea,
    open: &[TabArea],
    room: bool,
    x: f32,
    width: f32,
) -> TabArea {
    let edge = (width * EDGE_SHARE).min(EDGE_MAX);
    let side = match over {
        TabArea::Center if x < edge => TabArea::Left,
        TabArea::Center if x > width - edge => TabArea::Right,
        _ => return over,
    };
    match room && !open.contains(&side) {
        true => side,
        false => over,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_of_the_center_make_side_areas() {
        let alone = [TabArea::Center];
        let at = |x| target(TabArea::Center, &alone, true, x, 600.);
        assert_eq!(at(10.), TabArea::Left);
        assert_eq!(at(300.), TabArea::Center);
        assert_eq!(at(590.), TabArea::Right);
        // The edge of a wide center is no wider than a hand needs.
        assert_eq!(
            target(TabArea::Center, &alone, true, 200., 1600.),
            TabArea::Center
        );
    }

    #[test]
    fn an_open_area_or_a_narrow_window_takes_the_tab_as_it_is() {
        let two = [TabArea::Center, TabArea::Right];
        let at = |over, room, x| target(over, &two, room, x, 600.);
        assert_eq!(at(TabArea::Center, true, 590.), TabArea::Center);
        assert_eq!(at(TabArea::Center, true, 10.), TabArea::Left);
        assert_eq!(at(TabArea::Center, false, 10.), TabArea::Center);
        assert_eq!(at(TabArea::Right, true, 590.), TabArea::Right);
    }
}
