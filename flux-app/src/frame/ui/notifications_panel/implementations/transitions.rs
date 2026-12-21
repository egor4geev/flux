use std::time::{Instant, SystemTime};

use gpui::prelude::*;
use gpui::{AnyElement, Window, div};

use crate::base::motion::{self, Leaving};
use crate::frame::ui::notifications_panel::Removed;

/// Whether a removed row is still drawn: until the gap it leaves has closed (`close_up` — rows are
/// left), else until it has faded out.
pub(in crate::frame::ui::notifications_panel) fn still_leaving(
    removed: &Leaving<Removed>,
    close_up: bool,
) -> bool {
    if close_up && removed.value.height.is_some() {
        motion::running(removed.since, motion::SMOOTH)
    } else {
        !removed.done()
    }
}

/// `row`, removed, on its way out: fading and shrinking a little, taking no input, while its
/// height closes up (`close_up`) and the rows below glide into its place.
pub(in crate::frame::ui::notifications_panel) fn leaving_row(
    removed: &Leaving<Removed>,
    row: AnyElement,
    close_up: bool,
    window: &Window,
) -> AnyElement {
    let fading = motion::leaving_style(div().child(row), removed.progress(window), (0.5, 0.5));
    let row = match removed.value.height {
        Some(height) if close_up => {
            let open = 1. - motion::animate(removed.since, motion::SMOOTH, window);
            div().h(height * open).overflow_hidden().child(fading)
        }
        _ => div().child(fading),
    };
    motion::inert(row).into_any_element()
}

/// How far the entry that arrived `at` has come in, 0 → 1, asking for the next frame until it has.
/// The journal draws every entry anew on each change, so the entry's own time drives it, not the
/// row: one that came while the window was hidden is simply there.
pub(in crate::frame::ui::notifications_panel) fn arrival(at: SystemTime, window: &Window) -> f32 {
    let age = SystemTime::now().duration_since(at).unwrap_or_default();
    if age >= motion::SMOOTH.duration() {
        return 1.;
    }
    Instant::now()
        .checked_sub(age)
        .map_or(1., |since| motion::animate(since, motion::SMOOTH, window))
}
