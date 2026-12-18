use std::sync::Arc;
use std::time::Instant;

use flux_plugin::api::dialogs::DialogLevel;
use futures::channel::oneshot;
use gpui::{FocusHandle, SharedString};

use crate::plugins::ui::form::{Field, OpenMenu};

/// A plugin's form.
pub struct FormDialog {
    /// The plugin that asks.
    pub(in crate::plugins::ui::form) plugin: Arc<str>,
    pub(in crate::plugins::ui::form) level: DialogLevel,
    pub(in crate::plugins::ui::form) title: SharedString,
    pub(in crate::plugins::ui::form) message: Option<SharedString>,
    pub(in crate::plugins::ui::form) error: Option<SharedString>,
    pub(in crate::plugins::ui::form) confirm: SharedString,
    pub(in crate::plugins::ui::form) fields: Vec<Field>,
    /// The dialog's own focus: the fields are inside it, so the window's modal layer knows the focus
    /// is the dialog's whichever field has it.
    pub(in crate::plugins::ui::form) focus_handle: FocusHandle,
    pub(in crate::plugins::ui::form) sender: Option<oneshot::Sender<Vec<(String, String)>>>,
    pub(in crate::plugins::ui::form) menu: Option<OpenMenu>,
    /// The window focuses the dialog itself: the first field takes the keyboard then (on the first
    /// frame — focus events don't come to a window that isn't active).
    pub(in crate::plugins::ui::form) focus_first: bool,
    /// When the form was answered: it stays [`RE_ASK_GRACE`](crate::plugins::ui::form::RE_ASK_GRACE) for its plugin to ask again.
    pub(in crate::plugins::ui::form) answered: Option<Instant>,
}
