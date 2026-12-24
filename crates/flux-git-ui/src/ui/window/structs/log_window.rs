use gpui::{Entity, FocusHandle, Subscription};

use crate::ui::window::GitWindow;

pub struct LogWindow {
    pub(in crate::ui::window) inner: Entity<GitWindow>,
    /// The island draws the tabs again.
    pub(in crate::ui::window) given_back: bool,
    pub(in crate::ui::window) focus_handle: FocusHandle,
    pub(in crate::ui::window) _subscriptions: [Subscription; 3],
}
