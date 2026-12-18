use std::collections::VecDeque;

use gpui::{Entity, FocusHandle, ScrollHandle};

use crate::base::components as ui;
use crate::base::motion;
use crate::base::ui::dialog::{Answered, Backdrop, Queued, Ticket};

/// The dialogs of a window: the first one shown, the rest wait.
pub(in crate::base::ui::dialog) struct DialogLayer {
    pub(in crate::base::ui::dialog) focus_handle: FocusHandle,
    pub(in crate::base::ui::dialog) queue: VecDeque<Queued>,
    /// Where the focus goes back when the last dialog closes.
    pub(in crate::base::ui::dialog) restore_focus: Option<FocusHandle>,
    /// The focused button of the shown dialog.
    pub(in crate::base::ui::dialog) selected: Option<usize>,
    pub(in crate::base::ui::dialog) dont_ask_again: bool,
    pub(in crate::base::ui::dialog) details_scroll: ScrollHandle,
    /// The details were just copied: the Copy button says so.
    pub(in crate::base::ui::dialog) copied: ui::Copied,
    pub(in crate::base::ui::dialog) backdrop: Backdrop,
    /// The answered dialog, fading out.
    pub(in crate::base::ui::dialog) leaving: Option<motion::Leaving<Answered>>,
    /// The ticket that keeps the layer in gpui's slot for the last dialog's exit.
    pub(in crate::base::ui::dialog) exit_ticket: Option<Entity<Ticket>>,
}
