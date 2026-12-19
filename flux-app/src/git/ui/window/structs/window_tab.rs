use gpui::{Entity, Subscription};

use crate::git::log::GitLogView;

pub(in crate::git::ui::window) struct WindowTab {
    pub(in crate::git::ui::window) view: Entity<GitLogView>,
    pub(in crate::git::ui::window) _subscription: Subscription,
}
