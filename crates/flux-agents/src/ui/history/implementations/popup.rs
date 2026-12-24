use std::cell::Cell;
use std::collections::HashSet;

use flux_agent::SavedSession;
use gpui::{Action, App, Entity, KeyBinding, Window};

use crate::{self as agents, AgentStore};
use flux_base::keymap;
use flux_base::picker;

pub fn init(cx: &mut App) {
    keymap::bind_keys(
        cx,
        [
            KeyBinding::new(
                "cmd-backspace",
                picker::DeleteSelected,
                Some("ClaudeHistory > TextInput"),
            ),
            KeyBinding::new(
                "cmd-backspace",
                picker::DeleteSelected,
                Some("ClaudeHistory"),
            ),
        ],
    );
}

thread_local! {
    /// The row the popup comes back on after a deletion (it closes for the question), and whether
    /// it showed the archive.
    pub(in crate::ui::history) static RESELECT: Cell<Option<(usize, bool)>> = const { Cell::new(None) };
}

/// The ids of the sessions open in the window.
pub(in crate::ui::history) fn open_ids(
    store: &Entity<AgentStore>,
    cx: &gpui::App,
) -> HashSet<String> {
    store
        .read(cx)
        .sessions()
        .iter()
        .filter_map(|session| session.read(cx).session_id().map(str::to_string))
        .collect()
}

/// A saved session chosen in the history: back in a tab (an open one is brought into sight where it
/// is); while `claude` isn't ready, the console says why.
pub fn resume(
    store: &Entity<AgentStore>,
    saved: &SavedSession,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let was_open = open_ids(store, cx).contains(&saved.id);
    let session = store.update(cx, |store, cx| store.resume(saved, cx));
    let action: Box<dyn Action> = match session {
        // A new one comes into sight by itself (`AgentStoreEvent::SessionAdded`).
        Some(_) if !was_open => return,
        Some(session) => Box::new(agents::ShowSession(session.entity_id())),
        // Not ready: "New Session" shows the window, which says what to do.
        None => Box::new(agents::NewSession),
    };
    window.dispatch_action(action, cx);
}
