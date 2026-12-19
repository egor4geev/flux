//! The notifications over a window.

use gpui::prelude::*;
use gpui::{App, Entity, IntoElement, div, px};

use crate::base::components::{GAP, STATUS_BAR_HEIGHT};
use crate::base::ui::notifications::Notifications;

/// The cards over the window: in the bottom right corner, above the status bar.
pub fn overlay(
    notifications: &Entity<Notifications>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    if notifications.read(cx).is_empty() {
        return None;
    }
    Some(
        div()
            .absolute()
            .bottom(px(STATUS_BAR_HEIGHT + GAP))
            .right(px(GAP + 4.))
            .child(notifications.clone()),
    )
}
