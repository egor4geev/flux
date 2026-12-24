//! The changes of files open in tabs, in the project's saved state: a layout "file, chat, diff" is
//! the same after a restart.

use std::path::Path;

use flux_core::Document;
use gpui::{App, AppContext, Context, Window};

use crate::editor::diff_view::{DiffView, DiffViewEvent};
use crate::project::state::SavedDiff;
use crate::workspace::{OpenError, Tab, TabItem, Workspace, canonical, read_document};

/// The working copy of a saved diff, read off the main thread: `None` — the file is gone, and the
/// diff shows its deletion.
pub(in crate::workspace) fn read_working_copy(path: &Path) -> Result<Option<Document>, OpenError> {
    if !path.exists() {
        return Ok(None);
    }
    read_document(path.to_path_buf()).map(Some)
}

impl Workspace {
    /// The tabs with the changes of a file, for the project's state.
    pub(in crate::workspace) fn saved_diffs(&self, cx: &App) -> Vec<SavedDiff> {
        let mut diffs = Vec::new();
        let mut index = 0;
        for (position, tab) in self.tabs.iter().enumerate() {
            // Chats and terminals come back by themselves, if at all.
            if matches!(tab.item, TabItem::Agent(_) | TabItem::Terminal(_)) {
                continue;
            }
            index += 1;
            let Some(view) = tab.item.diff().map(|view| view.read(cx)) else {
                continue;
            };
            if view.compares().is_some() || view.is_proposal() {
                continue;
            }
            let active = position == self.active;
            diffs.push(SavedDiff {
                path: view.path().to_path_buf(),
                index: index - 1,
                active,
                area: tab.area,
                pinned: tab.pinned,
                shown: !active && self.areas.is_shown(tab.area, tab.item.entity_id()),
            });
        }
        diffs
    }

    /// The saved diffs, their files read, at their places among the restored tabs. A file open in a
    /// tab shares its editor with the diff, as when the diff is opened by hand.
    pub(in crate::workspace) fn restore_diffs(
        &mut self,
        saved: &[SavedDiff],
        files: Vec<Result<Option<Document>, OpenError>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_empty = self.tabs.is_empty();
        let mut forward = None;
        for (saved, file) in saved.iter().zip(files) {
            let Ok(document) = file else {
                continue;
            };
            let target = canonical(&saved.path);
            let open = self.tabs.iter().find_map(|tab| {
                let editor = tab.item.editor()?;
                let path = editor.read(cx).document().path().map(canonical)?;
                (path == target).then(|| editor.clone())
            });
            let owns = open.is_none() && document.is_some();
            let working =
                open.or_else(|| document.map(|document| self.new_editor(document, window, cx)));
            let path = saved.path.clone();
            let git = self.git.clone();
            let view = cx.new(|cx| DiffView::new(path, git, working, owns, window, cx));
            let subscriptions = vec![
                cx.observe(&view, |_, _, cx| cx.notify()),
                cx.subscribe_in(&view, window, |this, view, event, window, cx| match event {
                    DiffViewEvent::OpenFile(location) => {
                        this.open_location(location.clone(), true, window, cx)
                    }
                    DiffViewEvent::Close => this.close_diff_tab(view.clone(), window, cx),
                }),
            ];
            let id = view.entity_id();
            if saved.shown {
                self.areas.show(saved.area, id);
            }
            let at = saved.index.min(self.tabs.len());
            if !self.tabs.is_empty() && at <= self.active {
                self.active += 1;
            }
            self.tabs.insert(
                at,
                Tab {
                    item: TabItem::Diff(view),
                    area: saved.area,
                    pinned: saved.pinned,
                    _subscriptions: subscriptions,
                },
            );
            if saved.active {
                forward = Some(id);
            }
        }
        let index = forward
            .and_then(|id| self.index_of_item(id))
            .or_else(|| self.come_into_sight(was_empty));
        let index = self.pins_first(index);
        if let Some(index) = index {
            self.notice = None;
            self.activate_unless_covered(index, window, cx);
        }
        cx.notify();
    }
}
