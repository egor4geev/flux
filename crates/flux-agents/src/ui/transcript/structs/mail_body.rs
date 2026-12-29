use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use flux_agent::EntryId;
use gpui::{AnyElement, Pixels, WeakEntity};

use crate::chat::AgentChat;
use crate::ui::transcript::MailMeasure;
use flux_base::selection::Drawn;

/// Wraps a mailbox message's Markdown body so its actual wrapped visual lines are measured during
/// `prepaint` and mouse selection is clipped strictly to the visible fold when collapsed.
pub(in crate::ui::transcript) struct MailBody {
    pub(in crate::ui::transcript) element: AnyElement,
    pub(in crate::ui::transcript) chat: WeakEntity<AgentChat>,
    pub(in crate::ui::transcript) entry_id: EntryId,
    pub(in crate::ui::transcript) frame: u64,
    pub(in crate::ui::transcript) text_len: usize,
    pub(in crate::ui::transcript) expanded: bool,
    pub(in crate::ui::transcript) rendered_collapsible: bool,
    pub(in crate::ui::transcript) clip_height: Option<Pixels>,
    pub(in crate::ui::transcript) drawn: Drawn,
    pub(in crate::ui::transcript) measure: Rc<RefCell<HashMap<EntryId, MailMeasure>>>,
    pub(in crate::ui::transcript) remeasured: Rc<Cell<bool>>,
}
