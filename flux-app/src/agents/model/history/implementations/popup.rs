use std::cell::Cell;
use std::collections::HashSet;

use flux_agent::SavedSession;
use gpui::{Action, App, Context, Entity, KeyBinding, Pixels, Point, Window};

use crate::agents::model::history::HistoryDelegate;
use crate::agents::{self, ClaudeStore};
use crate::base::keymap;
use crate::base::picker::{self, Picker};
use crate::workspace::Workspace;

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
    /// The row the history comes back on after a deletion (it closes for the question).
    pub(in crate::agents::model::history) static RESELECT: Cell<Option<usize>> = const { Cell::new(None) };
}

// --- The popup ---

/// "Resume Session…": the history popup, centered under the title bar.
pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    open_at(workspace, None, window, cx)
}

/// The history popup at `anchor`, or centered under the title bar.
pub fn open_at(
    workspace: &mut Workspace,
    anchor: Option<Point<Pixels>>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let store = workspace.claude.clone();
    let open = open_ids(&store, cx);
    let history = store.update(cx, |store, cx| store.history(cx));
    let reselect = RESELECT.with(Cell::take);
    workspace.toggle_modal(window, cx, move |window, cx| {
        let picker = Picker::new(HistoryDelegate::new(store, open), window, cx);
        cx.spawn(async move |picker, cx| {
            let sessions = history.await;
            picker
                .update(cx, |picker, cx| {
                    picker.delegate.set_sessions(sessions);
                    if let Some(index) = reselect {
                        picker.set_selected(index, cx);
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
        picker
    });
    if let Some(anchor) = anchor {
        workspace.anchor_modal(anchor);
    }
}

/// The ids of the sessions open in the window.
fn open_ids(store: &Entity<ClaudeStore>, cx: &gpui::App) -> HashSet<String> {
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
    store: &Entity<ClaudeStore>,
    saved: &SavedSession,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let was_open = open_ids(store, cx).contains(&saved.id);
    let session = store.update(cx, |store, cx| store.resume(saved, cx));
    let action: Box<dyn Action> = match session {
        // A new one comes into sight by itself (`ClaudeStoreEvent::SessionAdded`).
        Some(_) if !was_open => return,
        Some(session) => Box::new(agents::ShowSession(session.entity_id())),
        // Not ready: "New Session" shows the window, which says what to do.
        None => Box::new(agents::NewSession),
    };
    window.dispatch_action(action, cx);
}
