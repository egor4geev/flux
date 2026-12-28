//! The notifications over a window.

use gpui::prelude::*;
use gpui::{App, Entity, div, px};

use crate::components::{GAP, STATUS_BAR_HEIGHT};
use crate::ui::notifications::Notifications;

/// The cards over the window: in the bottom right corner, above the status bar.
pub fn overlay(
    notifications: &Entity<Notifications>,
    measure: impl Fn(gpui::Bounds<gpui::Pixels>, &mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> Option<gpui::Div> {
    if notifications.read(cx).is_empty() {
        return None;
    }
    Some(
        div()
            .absolute()
            .bottom(px(STATUS_BAR_HEIGHT + GAP))
            .right(px(GAP + 4.))
            .child(notifications.clone())
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, win, cx| measure(bounds, win, cx),
                )
                .absolute()
                .inset_0(),
            ),
    )
}
