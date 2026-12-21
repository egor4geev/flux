use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use flux_agent::{EntryId, Session};
use gpui::{Entity, WeakEntity};

use crate::agents::api::SessionToolHost;
use crate::agents::chat::ClaudeChat;
use crate::agents::session::ClaudeSession;
use crate::agents::ui::transcript::{LiveBlock, Redraw, TranscriptState};
use crate::base::markdown::Marks;
use crate::base::theme::{Theme, UiColors};

/// Draws entries; borrows what it needs for one frame.
pub(in crate::agents::ui::transcript) struct Renderer<'a> {
    pub(in crate::agents::ui::transcript) ui: UiColors,
    pub(in crate::agents::ui::transcript) theme: &'a Theme,
    pub(in crate::agents::ui::transcript) state: &'a TranscriptState,
    pub(in crate::agents::ui::transcript) chat: WeakEntity<ClaudeChat>,
    pub(in crate::agents::ui::transcript) session: &'a Entity<ClaudeSession>,
    pub(in crate::agents::ui::transcript) descriptor: &'a flux_agent::AgentDescriptor,
    pub(in crate::agents::ui::transcript) can_rollback: bool,
    pub(in crate::agents::ui::transcript) model: &'a Session,
    /// The window's plugins' tools in the session: their steps' titles, icons and answers.
    pub(in crate::agents::ui::transcript) plugin_tools: &'a dyn SessionToolHost,
    pub(in crate::agents::ui::transcript) root: &'a Path,
    /// Claude's task list: a task update names its task.
    pub(in crate::agents::ui::transcript) tasks: &'a [flux_agent::TaskItem],
    /// A subagent's conversation (its avatar instead of Claude's).
    pub(in crate::agents::ui::transcript) agent: bool,
    /// The block of the country check in force: the last note of a block is live while it lasts.
    pub(in crate::agents::ui::transcript) block: Option<LiveBlock>,
    /// The search's marks by entry, made on first use: an entry's texts share its count.
    pub(in crate::agents::ui::transcript) marks: RefCell<HashMap<EntryId, Rc<Marks>>>,
    /// How soon what moves in the item wants the next frame.
    pub(in crate::agents::ui::transcript) redraw: Cell<Redraw>,
}
