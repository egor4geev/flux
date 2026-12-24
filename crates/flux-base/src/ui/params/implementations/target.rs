//! Where a link leads on a page: scrolling there, the flash, the focus.

use std::time::{Duration, Instant};

use gpui::{App, Bounds, Global, Pixels, ScrollHandle, SharedString, Window, px};

use crate::ui::params::{Corners, Place, Target};

/// How long a place found flashes.
pub(in crate::ui::params) const FLASH: Duration = Duration::from_millis(1800);

impl Global for Target {}

/// Leads to the place `id` of the page drawn next, which scrolls in `scroll`: the page scrolls there, the
/// place flashes, and the control of a parameter takes the focus. The page may still be loading: the
/// request waits until the place is drawn or another one is asked for.
pub fn lead_to(
    id: impl Into<SharedString>,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) {
    let number = cx.try_global::<Target>().map_or(0, |last| last.number + 1);
    cx.set_global(Target {
        window: window.window_handle().window_id(),
        id: id.into(),
        scroll: scroll.clone(),
        focus: true,
        reached: None,
        number,
    });
    window.refresh();
}

/// A place of a page [`lead_to`] finds by `id`: the first child of a `relative()` element, whose whole
/// space flashes. [`ParamRow`](crate::ui::params::ParamRow) and [`Line::place`](crate::ui::params::Line::place)
/// have one.
pub fn place(id: impl Into<SharedString>) -> Place {
    Place {
        id: id.into(),
        corners: Corners::ALL,
    }
}

impl Target {
    /// The link of this window, if it leads to `id`.
    pub(in crate::ui::params) fn at<'a>(
        id: &str,
        window: &Window,
        cx: &'a App,
    ) -> Option<&'a Target> {
        let window = window.window_handle().window_id();
        cx.try_global::<Target>()
            .filter(|target| target.window == window && target.id == id)
    }

    /// Whether the control of the parameter `id` must take the focus now; asked once.
    pub(in crate::ui::params) fn takes_focus(id: &str, window: &Window, cx: &mut App) -> bool {
        let waits = Self::at(id, window, cx).is_some_and(|target| target.focus);
        if waits {
            cx.global_mut::<Target>().focus = false;
        }
        waits
    }
}

/// The place of the link `number` was laid out at `bounds`: scrolls it to the middle of the page, and the
/// flash begins. Called after the frame, when the page knows how far it scrolls.
pub(in crate::ui::params) fn reached(
    number: usize,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(target) = cx.try_global::<Target>() else {
        return;
    };
    if target.number != number || target.reached.is_some() {
        return;
    }
    let scroll = target.scroll.clone();
    let mut offset = scroll.offset();
    offset.y = centered(
        offset.y,
        scroll.max_offset().height,
        scroll.bounds(),
        bounds,
    );
    scroll.set_offset(offset);
    cx.global_mut::<Target>().reached = Some(Instant::now());
    window.refresh();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(FLASH).await;
            cx.update(|window, cx| {
                if cx
                    .try_global::<Target>()
                    .is_some_and(|target| target.number == number)
                {
                    cx.remove_global::<Target>();
                    window.refresh();
                }
            })
            .ok();
        })
        .detach();
}

/// The scroll offset that brings `place` to the middle of `view` (its top to the top, when it is higher).
fn centered(
    offset: Pixels,
    farthest: Pixels,
    view: Bounds<Pixels>,
    place: Bounds<Pixels>,
) -> Pixels {
    let shift = if place.size.height > view.size.height {
        place.top() - view.top()
    } else {
        place.center().y - view.center().y
    };
    (offset - shift).max(-farthest).min(px(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn a_place_comes_to_the_middle_as_far_as_the_page_scrolls() {
        let rect =
            |top: f32, height: f32| Bounds::new(point(px(0.), px(top)), size(px(100.), px(height)));
        let view = rect(100., 400.);
        let at = |offset: f32, place| centered(px(offset), px(1000.), view, place);
        assert_eq!(at(0., rect(780., 40.)), px(-500.));
        // Already scrolled: the place is drawn where the scroll has put it.
        assert_eq!(at(-500., rect(280., 40.)), px(-500.));
        // Near the ends the page stops.
        assert_eq!(at(0., rect(110., 40.)), px(0.));
        assert_eq!(at(0., rect(5000., 40.)), px(-1000.));
        // Higher than the page: from its beginning.
        assert_eq!(at(0., rect(300., 900.)), px(-200.));
    }
}
