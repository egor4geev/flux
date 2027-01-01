//! The merge tool over the workspace: opened for a conflicted file, and what comes after it.

use std::path::PathBuf;

use gpui::{App, Context, Entity, SharedString, Window};

use super::Workspace;
use crate::editor::merge_view::{MergeView, MergeViewEvent};
use crate::git::conflicts_dialog::opened_from_dialog;

impl Workspace {
    /// Opens the merge tool for a conflicted file.
    pub fn open_merge(
        &mut self,
        repo: usize,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.modal_view::<MergeView>() {
            if open.read(cx).path() == path {
                return;
            }
            if self.merge_stays(window, cx) {
                return;
            }
            self.dismiss_modal(window, cx);
        }
        // The user is resolving now: cards that only point at the conflicts go.
        self.dismiss_notifications(&["git::ResolveConflicts"], cx);
        let git = self.git().clone();
        self.toggle_dialog(window, cx, move |window, cx| {
            MergeView::new(repo, path, git, window, cx)
        });
        let Some(view) = self.modal_view::<MergeView>() else {
            return;
        };
        cx.subscribe_in(&view, window, Self::merge_event).detach();
    }

    fn merge_event(
        &mut self,
        view: &Entity<MergeView>,
        event: &MergeViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.modal_view::<MergeView>().as_ref() != Some(view) {
            return;
        }
        let path = view.read(cx).path().to_path_buf();
        let from_list = opened_from_dialog(&path, cx);
        self.dismiss_modal(window, cx);
        match event {
            // From the list and nothing done: back to it, while there is something in it.
            MergeViewEvent::Close => {
                if from_list && !self.git().read(cx).conflicts().is_empty() {
                    self.show_conflicts_dialog(None, window, cx);
                }
            }
            // The list again: the next file, or what the operation needs now.
            MergeViewEvent::Resolved { repo, note, .. } => {
                let note = SharedString::from(note.clone());
                self.show_conflicts_dialog(Some((*repo, note)), window, cx);
            }
            MergeViewEvent::OpenFile(location) => {
                self.open_location(location.clone(), true, window, cx)
            }
        }
    }

    /// The merge that is open, with something decided and not applied.
    pub(super) fn merge_in_progress(&self, cx: &App) -> Option<Entity<MergeView>> {
        let merge = self.modal_view::<MergeView>()?;
        merge.read(cx).is_modified(cx).then_some(merge)
    }

    /// The open merge has a result that isn't applied: it asks, and what was to come instead of it doesn't.
    pub(super) fn merge_stays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(merge) = self.merge_in_progress(cx) else {
            return false;
        };
        merge.update(cx, |merge, cx| merge.close(window, cx));
        true
    }

    /// Something in the window would be lost with it: a document, a merge, the configurations.
    pub(super) fn has_unsaved(&self, cx: &App) -> bool {
        self.tabs.iter().any(|tab| tab.item.is_modified(cx))
            || self.merge_in_progress(cx).is_some()
            || self.unsaved_configs(cx).is_some()
    }
}
