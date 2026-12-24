use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use flux_agent::{EntryId, Session};
use gpui::{Entity, WeakEntity};

use crate::api::SessionToolHost;
use crate::chat::AgentChat;
use crate::session::AgentSession;
use crate::ui::transcript::{LiveBlock, Redraw, TranscriptState};
use flux_base::markdown::Marks;
use flux_base::theme::{Theme, UiColors};

/// Draws entries; borrows what it needs for one frame.
pub(in crate::ui::transcript) struct Renderer<'a> {
    pub(in crate::ui::transcript) ui: UiColors,
    pub(in crate::ui::transcript) theme: &'a Theme,
    pub(in crate::ui::transcript) state: &'a TranscriptState,
    pub(in crate::ui::transcript) chat: WeakEntity<AgentChat>,
    pub(in crate::ui::transcript) session: &'a Entity<AgentSession>,
    pub(in crate::ui::transcript) descriptor: &'a flux_agent::AgentDescriptor,
    pub(in crate::ui::transcript) can_rollback: bool,
    pub(in crate::ui::transcript) model: &'a Session,
    /// The window's plugins' tools in the session: their steps' titles, icons and answers.
    pub(in crate::ui::transcript) plugin_tools: &'a dyn SessionToolHost,
    pub(in crate::ui::transcript) root: &'a Path,
    /// Claude's task list: a task update names its task.
    pub(in crate::ui::transcript) tasks: &'a [flux_agent::TaskItem],
    /// A subagent's conversation (its avatar instead of Claude's).
    pub(in crate::ui::transcript) agent: bool,
    /// The item belongs to the conversation's last turn: the session's model and effort are its.
    pub(in crate::ui::transcript) last_turn: bool,
    /// The block of the country check in force: the last note of a block is live while it lasts.
    pub(in crate::ui::transcript) block: Option<LiveBlock>,
    /// When the agent's used-up limit resets, while it is used up.
    pub(in crate::ui::transcript) limit_reset: Option<SystemTime>,
    /// The search's marks by entry, made on first use: an entry's texts share its count.
    pub(in crate::ui::transcript) marks: RefCell<HashMap<EntryId, Rc<Marks>>>,
    /// How soon what moves in the item wants the next frame.
    pub(in crate::ui::transcript) redraw: Cell<Redraw>,
}
