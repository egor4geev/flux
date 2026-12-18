use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use flux_plugin::api::ui::{TreeRow, View};
use gpui::prelude::*;
use gpui::{App, Bounds, Pixels, Window, px};

/// Records the visible area of a view's content (its first child) as drawn.
pub(in crate::plugins::ui::view) fn record_area(
    area: &Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
    let area = area.clone();
    move |children, _, _| area.set(children.first().copied())
}

/// An element whose bottom edge is in the content's visible area, across from it: a popup can
/// open under it. One scrolled above or below is out of sight.
pub(in crate::plugins::ui::view) fn in_sight(
    element: Bounds<Pixels>,
    area: Bounds<Pixels>,
) -> bool {
    element.bottom() > area.top()
        && element.bottom() <= area.bottom() + px(1.)
        && element.right() > area.left()
        && element.left() < area.right()
}

/// The element scrolls along its own axis only. gpui turns a scroll along the other axis into its
/// own: a wheel's or a swipe's scroll down would slide a board's row sideways under its lanes.
pub(in crate::plugins::ui::view) fn own_axis_only<E: Styled>(mut element: E) -> E {
    element.style().restrict_scroll_to_axis = Some(true);
    element
}

/// Line breaks and tabs as spaces: the byte length stays the same.
pub(crate) fn single_line(text: &str) -> String {
    text.replace(['\n', '\r', '\t'], " ")
}

/// The plugin shows another screen (its list → a task's details, the loading → the board): the
/// root is another element, or most of the elements are new — a plugin may name the roots of all
/// its screens alike.
pub(in crate::plugins::ui::view) fn another_screen(before: &View, after: &View) -> bool {
    let (Some(old_root), Some(new_root)) = (before.elements.first(), after.elements.first()) else {
        return false;
    };
    if old_root.id != new_root.id {
        return true;
    }
    let old: HashSet<&str> = before
        .elements
        .iter()
        .map(|element| element.id.as_str())
        .collect();
    let kept = after
        .elements
        .iter()
        .filter(|element| old.contains(element.id.as_str()))
        .count();
    kept * 2 < after.elements.len()
}

/// The rows of `new` that `old` didn't have (by key), in their order, each with the side it comes
/// from ([`Arrival::side`](crate::plugins::ui::view::Arrival::side)). In a tree of cards — `moves`: each card's column before, and this
/// tree's column — a card from another column comes from that column's side; any other row
/// unfolds in place.
pub(in crate::plugins::ui::view) fn came_in(
    old: &[TreeRow],
    new: &[TreeRow],
    moves: Option<(&HashMap<String, usize>, usize)>,
) -> Vec<(String, f32)> {
    let old: HashSet<&str> = old.iter().map(|row| row.key.as_str()).collect();
    new.iter()
        .filter(|row| !old.contains(row.key.as_str()))
        .map(|row| {
            let from = moves.and_then(|(columns, column)| Some((*columns.get(&row.key)?, column)));
            let side = match from {
                Some((from, to)) if from < to => -1.,
                Some((from, to)) if from > to => 1.,
                _ => 0.,
            };
            (row.key.clone(), side)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn an_anchor_scrolled_out_of_sight_isnt_one() {
        let area = Bounds::new(
            gpui::point(px(0.), px(100.)),
            gpui::size(px(300.), px(400.)),
        );
        let at = |y: f32| Bounds::new(gpui::point(px(20.), px(y)), gpui::size(px(80.), px(20.)));
        assert!(in_sight(at(120.), area));
        // Its bottom edge at the area's bottom: still in sight.
        assert!(in_sight(at(480.), area));
        // Scrolled below the area, or above it.
        assert!(!in_sight(at(490.), area));
        assert!(!in_sight(at(60.), area));
        assert!(!in_sight(at(900.), area));
    }

    #[test]
    fn single_line_keeps_byte_lengths() {
        let text = "a\tb\nc\r";
        assert_eq!(single_line(text), "a b c ");
        assert_eq!(single_line(text).len(), text.len());
    }

    /// A trackpad's scroll event (gpui's patch, `ScrollGesture`: a board's row and its lanes take
    /// only the movement along the gesture's axis).
    fn swipe(phase: gpui::TouchPhase, x: f32, y: f32) -> gpui::ScrollWheelEvent {
        gpui::ScrollWheelEvent {
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(x), px(y))),
            touch_phase: phase,
            ..Default::default()
        }
    }

    #[test]
    fn a_swipe_keeps_to_its_predominant_axis() {
        use gpui::{Axis, ScrollGesture, TouchPhase};
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut gesture = ScrollGesture::default();
        // Fingers down (no movement yet), then a swipe down that drifts a little sideways: an
        // event of it alone would scroll sideways, the gesture doesn't.
        assert_eq!(
            gesture.update(&swipe(TouchPhase::Started, 0., 0.), at(0)),
            None
        );
        let down = [(0.5, -2.), (1., -3.), (-1., -6.), (3., -1.), (-2., 0.)];
        for (i, (x, y)) in down.into_iter().enumerate() {
            let event = swipe(TouchPhase::Moved, x, y);
            assert_eq!(
                gesture.update(&event, at(8 * i as u64)),
                Some(Axis::Vertical)
            );
        }
        // The fingers lift; the momentum keeps the axis.
        assert_eq!(
            gesture.update(&swipe(TouchPhase::Ended, 0., 0.), at(48)),
            None
        );
        let momentum = swipe(TouchPhase::Moved, 2., -1.);
        assert_eq!(gesture.update(&momentum, at(56)), Some(Axis::Vertical));
        // The next gesture decides again: sideways, with a little vertical movement.
        let sideways = [(3., 0.5), (5., -1.), (4., 2.), (0., -1.)];
        for (i, (x, y)) in sideways.into_iter().enumerate() {
            let phase = if i == 0 {
                TouchPhase::Started
            } else {
                TouchPhase::Moved
            };
            let event = swipe(phase, x, y);
            assert_eq!(
                gesture.update(&event, at(64 + 8 * i as u64)),
                Some(Axis::Horizontal)
            );
        }
        // Until the gesture has moved enough, each event goes its own way.
        assert_eq!(
            gesture.update(&swipe(TouchPhase::Started, 0.5, -1.), at(200)),
            Some(Axis::Vertical)
        );
        assert_eq!(
            gesture.update(&swipe(TouchPhase::Moved, 1.5, 0.), at(208)),
            Some(Axis::Horizontal)
        );
    }

    #[test]
    fn a_scroll_without_phases_starts_anew_after_a_pause() {
        use gpui::{Axis, ScrollGesture, TouchPhase};
        let start = Instant::now();
        let mut gesture = ScrollGesture::default();
        assert_eq!(
            gesture.update(&swipe(TouchPhase::Moved, 0., -6.), start),
            Some(Axis::Vertical)
        );
        let sideways = swipe(TouchPhase::Moved, 6., 0.);
        let soon = start + Duration::from_millis(16);
        assert_eq!(gesture.update(&sideways, soon), Some(Axis::Vertical));
        let later = soon + ScrollGesture::PAUSE + Duration::from_millis(1);
        assert_eq!(gesture.update(&sideways, later), Some(Axis::Horizontal));
    }

    #[test]
    fn a_wheel_step_is_a_gesture_by_itself() {
        use gpui::{Axis, ScrollDelta, ScrollGesture, ScrollWheelEvent};
        let wheel = |x: f32, y: f32| ScrollWheelEvent {
            delta: ScrollDelta::Lines(gpui::point(x, y)),
            ..Default::default()
        };
        let now = Instant::now();
        let mut gesture = ScrollGesture::default();
        assert_eq!(gesture.update(&wheel(0., -1.), now), Some(Axis::Vertical));
        // Shift+wheel: macOS sends it sideways.
        assert_eq!(gesture.update(&wheel(-1., 0.), now), Some(Axis::Horizontal));
        assert_eq!(gesture.axis(), Some(Axis::Horizontal));
    }

    #[test]
    fn a_diagonal_scroll_goes_down() {
        use gpui::{Axis, ScrollGesture};
        let axis = |x: f32, y: f32| ScrollGesture::predominant_axis(gpui::point(px(x), px(y)));
        assert_eq!(axis(0., 0.), None);
        assert_eq!(axis(5., -5.), Some(Axis::Vertical));
        assert_eq!(axis(-5.5, 5.), Some(Axis::Vertical));
        assert_eq!(axis(-6.5, 5.), Some(Axis::Horizontal));
        assert_eq!(axis(0.5, 0.), Some(Axis::Horizontal));
        assert_eq!(axis(0., 0.5), Some(Axis::Vertical));
    }
}
