use gpui::{Entity, Subscription};

use crate::log::GitLogView;

pub(in crate::ui::window) struct WindowTab {
    pub(in crate::ui::window) view: Entity<GitLogView>,
    pub(in crate::ui::window) _subscription: Subscription,
}
