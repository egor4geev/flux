use std::time::Instant;

use gpui::{ScrollHandle, SharedString, WindowId};

/// The place a link leads to now ([`lead_to`](crate::ui::params::lead_to)).
pub(in crate::ui::params) struct Target {
    pub(in crate::ui::params) window: WindowId,
    pub(in crate::ui::params) id: SharedString,
    /// What the page scrolls in.
    pub(in crate::ui::params) scroll: ScrollHandle,
    /// The control of the place waits for the focus.
    pub(in crate::ui::params) focus: bool,
    /// When the place was found and scrolled to; it flashes from then on.
    pub(in crate::ui::params) reached: Option<Instant>,
    /// Tells one link from the next.
    pub(in crate::ui::params) number: usize,
}
