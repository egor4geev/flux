use gpui::{Entity, SharedString, Subscription};

use crate::editor::Editor;
use crate::git::ui::rebase::OnMessage;

pub struct MessageDialog {
    pub(in crate::git::ui::rebase) title: SharedString,
    pub(in crate::git::ui::rebase) subtitle: SharedString,
    pub(in crate::git::ui::rebase) confirm_label: SharedString,
    pub(in crate::git::ui::rebase) message: Entity<Editor>,
    pub(in crate::git::ui::rebase) on_confirm: Option<OnMessage>,
    pub(in crate::git::ui::rebase) _subscription: Subscription,
}
