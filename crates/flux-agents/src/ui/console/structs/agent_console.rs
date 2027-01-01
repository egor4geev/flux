use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use gpui::{Bounds, Entity, EntityId, FocusHandle, Pixels, ScrollHandle, Subscription, WeakEntity};

use crate::AgentStore;
use crate::model::console::{Picks, RowKey, Section};
use crate::status::Tone;
use crate::ui::console::{FolderEdit, LiveStrips, Menu, Shown, Waiting};
use crate::ui::history::SessionsPopup;
use flux_base::input::TextInput;
use flux_base::motion::{Disclosure, Leaving};

pub struct AgentConsole {
    pub(in crate::ui::console) store: Entity<AgentStore>,
    pub(in crate::ui::console) focus_handle: FocusHandle,
    /// The search: titles, first prompts, agents and folders.
    pub(in crate::ui::console) filter: Entity<TextInput>,
    pub(in crate::ui::console) selected: Option<RowKey>,
    pub(in crate::ui::console) hovered: Option<RowKey>,
    /// Active agent filter chip (`None` = All, `Some("gemini")` = Gemini only, …).
    pub(in crate::ui::console) agent_filter: Option<String>,
    /// "Now" is open.
    pub(in crate::ui::console) now_open: bool,
    /// The search under "New Chat" is open (⌘F, the header's button).
    pub(in crate::ui::console) search_open: bool,
    /// The open histories (closed by default): folders' ids and
    /// [`ROOT_HISTORY`](crate::model::console::ROOT_HISTORY).
    pub(in crate::ui::console) folder_history_open: HashSet<String>,
    /// Level-1 parent keys whose level-2 subagents are currently collapsed.
    pub(in crate::ui::console) collapsed_parents: HashSet<String>,
    /// Active inline folder creation or rename input.
    pub(in crate::ui::console) folder_edit: Option<FolderEdit>,
    /// The selected row comes into sight on the next frame (the arrows, "Show in the Agents
    /// Console").
    pub(in crate::ui::console) scroll_to_selected: Rc<Cell<bool>>,
    /// Where the header's "Sessions" button is: its popup opens under it.
    pub(in crate::ui::console) sessions_button: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The popup the clock of the header has opened last.
    pub(in crate::ui::console) sessions_popup: Option<WeakEntity<SessionsPopup>>,
    /// The answers picked so far for a question card, by its request id: several questions go
    /// step by step, several answers toggle.
    pub(in crate::ui::console) picks: HashMap<String, Picks>,
    pub(in crate::ui::console) menu: Option<Menu>,
    pub(in crate::ui::console) scroll: ScrollHandle,
    /// The country check's last answer blocked Claude: while it asks again, the banner says so.
    pub(in crate::ui::console) region_blocked: bool,
    /// "Now" opening and closing: its chevron turns, its rows unfold.
    pub(in crate::ui::console) disclosure: Disclosure<Section>,
    /// The rows of the last frame, to tell the ones that have just come; `None` before the first.
    pub(in crate::ui::console) shown: Option<Shown>,
    /// The rows that came after the first frame, and when: they drop into place.
    pub(in crate::ui::console) arrivals: HashMap<RowKey, Instant>,
    /// Each live session's phrase tone, and when it last changed: the phrase fades in in its new
    /// tone (Working → Done → Asks).
    pub(in crate::ui::console) tones: HashMap<EntityId, (Tone, Option<Instant>)>,
    /// What each live session shows open under it — a question card as last drawn, a plan's
    /// approval — by its request.
    pub(in crate::ui::console) waiting: HashMap<EntityId, (String, Waiting)>,
    /// The cards just answered (here or in the chat): drawn on, taking no input, as they collapse.
    pub(in crate::ui::console) answered: HashMap<EntityId, Leaving<Waiting>>,
    /// The strips about what the agents run now.
    pub(in crate::ui::console) live: LiveStrips,
    pub(in crate::ui::console) _subscriptions: Vec<Subscription>,
}
