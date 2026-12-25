use std::collections::VecDeque;

use gpui::{Entity, FocusHandle, ScrollHandle};

use crate::components as ui;
use crate::motion;
use crate::ui::dialog::{Answered, Backdrop, Queued, Ticket};

/// The dialogs of a window: the first one shown, the rest wait.
pub(in crate::ui::dialog) struct DialogLayer {
    pub(in crate::ui::dialog) focus_handle: FocusHandle,
    pub(in crate::ui::dialog) queue: VecDeque<Queued>,
    /// Where the focus goes back when the last dialog closes.
    pub(in crate::ui::dialog) restore_focus: Option<FocusHandle>,
    /// The focused button of the shown dialog.
    pub(in crate::ui::dialog) selected: Option<usize>,
    pub(in crate::ui::dialog) dont_ask_again: bool,
    /// The folded details of the shown dialog were opened.
    pub(in crate::ui::dialog) unfolded: bool,
    pub(in crate::ui::dialog) details_scroll: ScrollHandle,
    /// The details were just copied: the Copy button says so.
    pub(in crate::ui::dialog) copied: ui::Copied,
    pub(in crate::ui::dialog) backdrop: Backdrop,
    /// The answered dialog, fading out.
    pub(in crate::ui::dialog) leaving: Option<motion::Leaving<Answered>>,
    /// The ticket that keeps the layer in gpui's slot for the last dialog's exit.
    pub(in crate::ui::dialog) exit_ticket: Option<Entity<Ticket>>,
}
