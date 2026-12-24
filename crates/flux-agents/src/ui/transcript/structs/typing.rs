use std::collections::HashMap;
use std::time::Instant;

use flux_agent::EntryId;
use gpui::Task;

use flux_base::settings::TypingSpeed;

use crate::ui::transcript::TypedEntry;

/// The answers being typed out in one transcript.
#[derive(Default)]
pub(in crate::ui::transcript) struct Typing {
    pub(in crate::ui::transcript) entries: HashMap<EntryId, TypedEntry>,
    /// The speed they were drawn with last.
    pub(in crate::ui::transcript) speed: TypingSpeed,
    /// Since when the session's changes wait to be drawn: long — the chat is out of sight.
    pub(in crate::ui::transcript) changed: Option<Instant>,
    /// Entries whose height may have changed since the list measured them.
    pub(in crate::ui::transcript) resized: Vec<EntryId>,
    /// The timer of the next letter, while `ticking`; it goes with the chat.
    pub(in crate::ui::transcript) timer: Option<Task<()>>,
    pub(in crate::ui::transcript) ticking: bool,
    /// What is in sight changed while the conversation was synced: the search counts again.
    pub(in crate::ui::transcript) recount: bool,
}
