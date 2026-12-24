use std::path::{Path, PathBuf};

use gpui::{App, Context, Entity, Focusable, Subscription, Window, prelude::*};

use super::structs::commit_panel_handle::CommitPanelHandle;
use super::{TabItem, Workspace, canonical, is_modified, owned_editor, read_document};
use crate::editor::Editor;
use crate::editor::diff_view::{DiffSide, DiffView, DiffViewEvent};
use crate::editor::merge_view::{MergeView, MergeViewEvent};
use crate::frame::launchpad::Tool;
use crate::git::api::CommitWindowEvent;
use crate::git::commit_panel::{CommitPanel, CommitPanelEvent};
use crate::git::commit_window::CommitWindow;
use crate::git::vcs_menu::rollback_file;
use crate::i18n::tr;

impl Workspace {
    /// Closes a diff; the working copy it opened without a tab is asked about if it has unsaved
    /// changes.
    pub(super) fn close_diff_tab(
        &mut self,
        view: Entity<DiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing {
            return;
        }
        let owned = owned_editor(&view, cx).filter(|editor| is_modified(editor, cx));
        let remove = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            if let Some(index) = this
                .tabs
                .iter()
                .position(|tab| tab.item.diff() == Some(&view))
            {
                // A tab without the keyboard leaves it where it is: a proposal answered on its
                // card closes by itself, and the chat's field has just got the keyboard back.
                let elsewhere = (!view.focus_handle(cx).contains_focused(window, cx))
                    .then(|| window.focused(cx))
                    .flatten();
                this.remove_tab_at(index, window, cx);
                if let Some(focused) = elsewhere {
                    window.focus(&focused);
                }
            }
        };
        let Some(editor) = owned else {
            return remove(self, window, cx);
        };
        let confirm = self.confirm(vec![editor], window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if confirm.await {
                this.update_in(cx, |this, window, cx| remove(this, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    // --- Git ---

    /// Opens the diff of a file against HEAD in a tab (or activates the one that is open). The right
    /// side is the file's editor: the one of its tab, otherwise a new one the diff holds; a deleted
    /// file has none.
    pub fn open_diff(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let target = canonical(&path);
        let open = self.tabs.iter().position(|tab| {
            tab.item.diff().is_some_and(|view| {
                let view = view.read(cx);
                // A comparison of the same file (a branch, a stash) and a Claude proposal of it
                // are other tabs.
                view.compares().is_none() && !view.is_proposal() && canonical(view.path()) == target
            })
        });
        if let Some(index) = open {
            return self.activate(index, window, cx);
        }
        let editor = self.tabs.iter().find_map(|tab| {
            let editor = tab.item.editor()?;
            let path = editor.read(cx).document().path().map(canonical)?;
            (path == target).then(|| editor.clone())
        });
        if let Some(editor) = editor {
            return self.add_diff_tab(path, Some(editor), false, window, cx);
        }
        if !path.exists() {
            return self.add_diff_tab(path, None, false, window, cx);
        }
        self.loading += 1;
        let read = cx.background_executor().spawn({
            let path = path.clone();
            async move { read_document(path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                match result {
                    Ok(document) => {
                        let editor = this.new_editor(document, window, cx);
                        this.add_diff_tab(path, Some(editor), true, window, cx)
                    }
                    Err(error) => this.report_dialog(vec![error], cx),
                }
            })
            .ok();
        })
        .detach();
    }

    fn add_diff_tab(
        &mut self,
        path: PathBuf,
        working: Option<Entity<Editor>>,
        owns_working: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git.clone();
        let view = cx.new(|cx| DiffView::new(path, git, working, owns_working, window, cx));
        let subscriptions = self.diff_tab_subscriptions(&view, window, cx);
        self.insert_tab(TabItem::Diff(view), subscriptions, None, window, cx);
    }

    /// A diff made elsewhere (a Claude proposal, `crate::agents::diff`) in a tab next to the active
    /// one; it closes itself with [`DiffViewEvent::Close`].
    pub(crate) fn add_diff_view_tab(
        &mut self,
        view: Entity<DiffView>,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscriptions = self.diff_tab_subscriptions(&view, window, cx);
        if focus {
            self.insert_tab(TabItem::Diff(view), subscriptions, None, window, cx);
        } else {
            // The keyboard stays where it was: the Claude chat answering a card, the user typing in
            // a file (a proposal of Claude or a plugin that arrives by itself must not take the
            // keys, nor hide the file they go to).
            self.insert_tab_quietly(TabItem::Diff(view), subscriptions, window, cx);
        }
    }

    /// A diff tab follows its view: redraws, Jump to Source, the file's rollback, closing itself.
    pub(super) fn diff_tab_subscriptions(
        &mut self,
        view: &Entity<DiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe(view, |_, _, cx| cx.notify()),
            cx.subscribe_in(view, window, |this, view, event, window, cx| match event {
                DiffViewEvent::OpenFile(location) => {
                    this.open_location(location.clone(), true, window, cx)
                }
                DiffViewEvent::RollBack => {
                    let path = view.read(cx).path().to_path_buf();
                    rollback_file(this.git.clone(), &path, window, cx)
                }
                DiffViewEvent::Close => this.close_diff_tab(view.clone(), window, cx),
            }),
        ]
    }

    /// The diff tabs of the window.
    pub(crate) fn diff_views(&self) -> Vec<Entity<DiffView>> {
        self.tabs
            .iter()
            .filter_map(|tab| tab.item.diff().cloned())
            .collect()
    }

    /// Goes to a diff's tab.
    pub(crate) fn activate_diff_view(
        &mut self,
        view: &Entity<DiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.item.diff() == Some(view))
        {
            self.activate(index, window, cx);
        }
    }

    /// Opens a comparison of a file at two revisions (or a revision and the working copy) in a
    /// diff tab, or activates the one that is open.
    pub fn open_compare(
        &mut self,
        path: PathBuf,
        repo: usize,
        left: DiffSide,
        right: DiffSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = canonical(&path);
        let open = self.tabs.iter().position(|tab| {
            tab.item.diff().is_some_and(|view| {
                let view = view.read(cx);
                canonical(view.path()) == target && view.compares() == Some((&left, &right))
            })
        });
        if let Some(index) = open {
            return self.activate(index, window, cx);
        }
        let working = (right == DiffSide::WorkingCopy)
            .then(|| {
                self.tabs.iter().find_map(|tab| {
                    let editor = tab.item.editor()?;
                    let path = editor.read(cx).document().path().map(canonical)?;
                    (path == target).then(|| editor.clone())
                })
            })
            .flatten();
        let needs_editor = right == DiffSide::WorkingCopy && working.is_none() && path.exists();
        if !needs_editor {
            return self.add_compare_tab(path, repo, left, right, working, false, window, cx);
        }
        self.loading += 1;
        let read = cx.background_executor().spawn({
            let path = path.clone();
            async move { read_document(path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                match result {
                    Ok(document) => {
                        let editor = this.new_editor(document, window, cx);
                        this.add_compare_tab(
                            path,
                            repo,
                            left,
                            right,
                            Some(editor),
                            true,
                            window,
                            cx,
                        )
                    }
                    Err(error) => this.report_dialog(vec![error], cx),
                }
            })
            .ok();
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    fn add_compare_tab(
        &mut self,
        path: PathBuf,
        repo: usize,
        left: DiffSide,
        right: DiffSide,
        working: Option<Entity<Editor>>,
        owns_working: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git.clone();
        let view = cx.new(|cx| {
            let mut view = DiffView::compare(path, repo, left, right, git, working, window, cx);
            view.set_owns_working(owns_working);
            view
        });
        let subscriptions = self.diff_tab_subscriptions(&view, window, cx);
        self.insert_tab(TabItem::Diff(view), subscriptions, None, window, cx);
    }

    /// Opens the merge tool for a conflicted file (or activates its tab).
    pub fn open_merge(
        &mut self,
        repo: usize,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The merge tool is a tab: a big window over the tabs gives way to it.
        self.dismiss_big_window(window, cx);
        let target = canonical(&path);
        let open = self.tabs.iter().position(|tab| {
            tab.item
                .merge()
                .is_some_and(|view| canonical(view.read(cx).path()) == target)
        });
        if let Some(index) = open {
            return self.activate(index, window, cx);
        }
        // The user is resolving now: cards that only point at the conflicts go.
        self.dismiss_notifications(&["git::ResolveConflicts"], cx);
        let git = self.git.clone();
        let view = cx.new(|cx| MergeView::new(repo, path, git, window, cx));
        let subscriptions = vec![
            cx.observe(&view, |_, _, cx| cx.notify()),
            cx.subscribe_in(&view, window, |this, view, event, window, cx| match event {
                MergeViewEvent::Close => {
                    if let Some(index) = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.merge() == Some(view))
                    {
                        this.remove_tab_at(index, window, cx);
                    }
                }
                MergeViewEvent::Resolved { repo, path, last } => {
                    let back = crate::git::conflicts_dialog::opened_from_dialog(path, cx);
                    if *last {
                        let git = this.git.clone();
                        crate::git::conflicts_dialog::notify_resolved(&git, *repo, cx);
                    } else if back {
                        // Opened from the Conflicts dialog: back to it, for the next file.
                        window.dispatch_action(
                            Box::new(flux_git_store::actions::ResolveConflicts),
                            cx,
                        );
                    }
                    if let Some(index) = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.merge() == Some(view))
                    {
                        this.remove_tab_at(index, window, cx);
                    }
                }
                MergeViewEvent::OpenFile(location) => {
                    this.open_location(location.clone(), true, window, cx)
                }
            }),
        ];
        self.insert_tab(TabItem::Merge(view), subscriptions, None, window, cx);
    }

    /// Closes the merge tool; an unapplied result is asked about first.
    pub(super) fn close_merge_tab(
        &mut self,
        view: Entity<MergeView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing {
            return;
        }
        let confirm = view.update(cx, |view, cx| view.confirm_close(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            if confirm.await {
                this.update_in(cx, |this, window, cx| {
                    if let Some(index) = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.merge() == Some(&view))
                    {
                        this.remove_tab_at(index, window, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// The Stash tab of the commit window (Unstash Changes…).
    pub fn show_stash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_commit_window(false, window, cx);
        if let Some(handle) = &self.commit_panel {
            handle
                .panel
                .update(cx, |panel, cx| panel.show_stash(window, cx));
        }
    }

    /// ⌘K (`focus_message`) and ⌘0: shows the commit window in place of the tree.
    pub fn show_commit_window(
        &mut self,
        focus_message: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.uncover(window, cx);
        let panel = self.commit_panel(window, cx);
        self.left.show_commit(self.file_tree.is_some());
        panel.update(cx, |panel, cx| {
            if focus_message {
                panel.focus_message(window, cx)
            } else {
                panel.focus_changes(window, cx)
            }
        });
        cx.notify();
    }

    /// ⌘0, as the Commit tool window in JetBrains IDEs: shows the commit window and focuses it; from
    /// the commit window, hides it (the tree comes back if it was there).
    pub fn toggle_commit_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self
            .commit_panel
            .as_ref()
            .is_some_and(|handle| handle.panel.read(cx).contains_focus(window, cx));
        if self.left.commit_open() && focused {
            return self.hide_commit_window(window, cx);
        }
        self.show_commit_window(false, window, cx)
    }

    pub(super) fn toggle_launchpad_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tool_open(Tool::Commit, cx) {
            self.left.forget_tree_before_commit();
            return self.hide_commit_window(window, cx);
        }
        self.show_commit_window(false, window, cx);
    }

    fn hide_commit_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self
            .commit_panel
            .as_ref()
            .is_some_and(|handle| handle.panel.read(cx).contains_focus(window, cx));
        self.left.hide_commit();
        if focused {
            self.focus_active(window, cx);
        }
        self.revealed = None;
        self.reveal_active(cx);
        cx.notify();
    }

    /// The commit window, made on first use.
    pub(crate) fn commit_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<CommitPanel> {
        if let Some(handle) = &self.commit_panel {
            return handle.panel.clone();
        }
        let git = self.git.clone();
        let width = self.left_width.clone();
        let claude = crate::agents::CommitAgents(self.claude.clone());
        let panel = cx.new(|cx| CommitPanel::new(git, Box::new(claude), width, window, cx));
        let subscription =
            cx.subscribe_in(&panel, window, |this, _, event, window, cx| match event {
                CommitPanelEvent::OpenWindow => this.open_commit_window(window, cx),
                CommitPanelEvent::Hide => this.hide_commit_window(window, cx),
                // The "Changes" window shows the diff itself.
                CommitPanelEvent::OpenDiff(_) | CommitPanelEvent::OpenClaudeDiff { .. }
                    if this.modal_is::<CommitWindow>() =>
                {
                    if let Some(view) = this.modal_view::<CommitWindow>() {
                        view.update(cx, |view, cx| view.focus_diff(window, cx));
                    }
                }
                CommitPanelEvent::OpenDiff(path) => this.open_diff(path.clone(), window, cx),
                CommitPanelEvent::OpenFile(path) => {
                    this.dismiss_commit_window(window, cx);
                    this.open_file(path.clone(), true, window, cx)
                }
                CommitPanelEvent::FocusEditor if this.modal_is::<CommitWindow>() => {
                    this.dismiss_commit_window(window, cx)
                }
                CommitPanelEvent::FocusEditor => this.focus_active(window, cx),
                CommitPanelEvent::Push => this.open_push(window, cx),
                CommitPanelEvent::Removed(paths) => this.documents_removed(paths, window, cx),
                // A file of a Claude changelist against its text before Claude (part 9.2).
                CommitPanelEvent::OpenClaudeDiff {
                    path,
                    repo,
                    original,
                } => this.open_compare(
                    path.clone(),
                    *repo,
                    DiffSide::Text {
                        label: tr("Before agent").to_string(),
                        text: original.clone(),
                    },
                    DiffSide::WorkingCopy,
                    window,
                    cx,
                ),
            });
        self.commit_panel = Some(CommitPanelHandle {
            panel: panel.clone(),
            _subscription: subscription,
        });
        panel
    }
    /// "Changes": the commit window's panel with the diff of the chosen file beside it, over the workspace.
    fn open_commit_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_is::<CommitWindow>() {
            return;
        }
        let panel = self.commit_panel(window, cx);
        let git = self.git.clone();
        self.toggle_dialog(window, cx, move |window, cx| {
            CommitWindow::new(git, panel, window, cx)
        });
        let Some(view) = self.modal_view::<CommitWindow>() else {
            return;
        };
        cx.subscribe_in(&view, window, |this, view, event, window, cx| match event {
            CommitWindowEvent::Working(path) => {
                let view = view.clone();
                this.give_working_copy(
                    path.clone(),
                    window,
                    cx,
                    move |path, editor, owned, window, cx| {
                        view.update(cx, |view, cx| {
                            view.show_working(path, editor, owned, window, cx)
                        })
                    },
                )
            }
            CommitWindowEvent::OpenFile(location) => {
                this.dismiss_commit_window(window, cx);
                this.open_location(location.clone(), true, window, cx)
            }
        })
        .detach();
    }

    fn dismiss_commit_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_is::<CommitWindow>() {
            self.dismiss_modal(window, cx);
        }
    }

    /// The editor of `path` for a big window (its `show_working` is `answer`): the one of its tab, otherwise a new one
    /// the window holds (`owned`).
    pub(super) fn give_working_copy(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        answer: impl FnOnce(&Path, Option<Entity<Editor>>, bool, &mut Window, &mut App) + 'static,
    ) {
        let target = canonical(&path);
        let open = self.tabs.iter().find_map(|tab| {
            let editor = tab.item.editor()?;
            let path = editor.read(cx).document().path().map(canonical)?;
            (path == target).then(|| editor.clone())
        });
        if open.is_some() {
            return answer(&path, open, false, window, cx);
        }
        let read = cx.background_executor().spawn({
            let path = path.clone();
            async move { read_document(path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                let editor = result
                    .ok()
                    .map(|document| this.new_editor(document, window, cx));
                let owned = editor.is_some();
                answer(&path, editor, owned, window, cx);
            })
            .ok();
        })
        .detach();
    }
}
