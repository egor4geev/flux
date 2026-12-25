use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_agent::SavedSession;
use gpui::{Bounds, Entity, FocusHandle, Pixels, ScrollHandle, Subscription, Task};

use crate::agents::AgentStore;
use crate::base::prompt_input::PromptInput;
use crate::frame::ui::start_screen::{
    ChatRow, PageMenu, PageWindow, ProjectRow, Sending, Shelf, Stop,
};

/// The start page of a window.
pub(crate) struct StartPage {
    /// The window's agents and chats.
    pub(in crate::frame::ui::start_screen) store: Entity<AgentStore>,
    /// Other open projects with their agents and chats.
    pub(in crate::frame::ui::start_screen) others: Vec<(PathBuf, Entity<AgentStore>)>,
    /// The page stands over an open project or tabs: there is something to go back to.
    pub(in crate::frame::ui::start_screen) over_window: bool,
    /// The plugins' large windows, opened from the header.
    pub(in crate::frame::ui::start_screen) windows: Vec<PageWindow>,
    /// The task's text.
    pub(in crate::frame::ui::start_screen) field: Entity<PromptInput>,
    /// The project chosen for the task (`Some(None)` — none); `None` — the window's own.
    pub(in crate::frame::ui::start_screen) project: Option<Option<PathBuf>>,
    /// The agent chosen for the task; `None` — the default one.
    pub(in crate::frame::ui::start_screen) agent: Option<String>,
    /// The mode chosen for each agent.
    pub(in crate::frame::ui::start_screen) modes: HashMap<String, String>,
    pub(in crate::frame::ui::start_screen) sending: Sending,
    pub(in crate::frame::ui::start_screen) shelf: Shelf,
    /// The chats of the projects no window has, from their histories.
    pub(in crate::frame::ui::start_screen) saved: Vec<(PathBuf, SavedSession)>,
    pub(in crate::frame::ui::start_screen) chats: Vec<ChatRow>,
    pub(in crate::frame::ui::start_screen) projects: Vec<ProjectRow>,
    /// The lists were read at least once: until then an empty one says nothing.
    pub(in crate::frame::ui::start_screen) loaded: bool,
    /// The keyboard outside the field.
    pub(in crate::frame::ui::start_screen) focus: FocusHandle,
    pub(in crate::frame::ui::start_screen) stop: Stop,
    /// The row the keyboard is on.
    pub(in crate::frame::ui::start_screen) row: usize,
    pub(in crate::frame::ui::start_screen) menu: Option<PageMenu>,
    /// Where the card's three choices were drawn: their menus open under them.
    pub(in crate::frame::ui::start_screen) chips: [Rc<Cell<Bounds<Pixels>>>; 3],
    pub(in crate::frame::ui::start_screen) scroll: ScrollHandle,
    pub(in crate::frame::ui::start_screen) reading: Option<Task<()>>,
    pub(in crate::frame::ui::start_screen) _subscriptions: Vec<Subscription>,
}
