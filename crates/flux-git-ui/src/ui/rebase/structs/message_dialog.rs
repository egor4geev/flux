use gpui::{Entity, SharedString, Subscription};

use crate::ui::rebase::OnMessage;
use flux_editor::Editor;

pub struct MessageDialog {
    pub(in crate::ui::rebase) title: SharedString,
    pub(in crate::ui::rebase) subtitle: SharedString,
    pub(in crate::ui::rebase) confirm_label: SharedString,
    pub(in crate::ui::rebase) message: Entity<Editor>,
    pub(in crate::ui::rebase) on_confirm: Option<OnMessage>,
    pub(in crate::ui::rebase) _subscription: Subscription,
}
