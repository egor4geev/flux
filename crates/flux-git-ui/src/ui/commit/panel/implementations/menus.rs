//! The mouse on the rows, and the panel's menus.

use crate::actions::UseMessage;
use crate::model::commit::panel::{GroupKind, RowKey, checkable, history_label};
use crate::ui::commit::panel::ROW_INSET;
use crate::ui::commit::panel::{
    AcceptTheirs, AcceptYours, AddToGitignore, CollapseAll, CommitPanel, CopyPath, Delete,
    ExpandAll, JumpToSource, Menu, MergeFile, MoveToChanges, Refresh, Rollback, ShowContextMenu,
    ShowDiff, ShowDiffWithHead, StashSelectedFiles, open_conflict,
};
use crate::ui::rows;
use crate::{self as git, Change, GitEvent};
use flux_base::actions::ShowSession;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_git::{ConflictKind, FileStatus};
use gpui::Focusable;
use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, EntityId, Pixels, Point, Window, px};

/// How many recent messages the history offers.
const HISTORY: usize = 20;

impl CommitPanel {
    pub(in crate::ui::commit::panel) fn click_row(
        &mut self,
        key: RowKey,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = Some(key.clone());
        let row = self.rows.iter().find(|row| row.key == key).cloned();
        match row {
            Some(row) if row.expandable() && click_count == 1 => {
                self.set_expanded(&row.key, !row.expanded, cx)
            }
            Some(_) if click_count == 2 => {
                if let Some(change) = self.selected_file().cloned() {
                    if change.status == FileStatus::Conflicted {
                        open_conflict(&change, window, cx);
                    } else {
                        self.open_diff_of(&change, cx);
                    }
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// The context menu for a row (or the empty space under the rows) at the cursor.
    pub(in crate::ui::commit::panel) fn secondary_click(
        &mut self,
        key: Option<RowKey>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = key;
        if let Some(session) = self.selected_claude_session() {
            return self.claude_menu(session, position, window, cx);
        }
        let file = self.selected_file().cloned();
        let row = self.selected_row().cloned();
        let conflicts = self.selected_conflicts();
        if !conflicts.is_empty() && row.as_ref().is_some_and(|row| !self.row_checkable(row)) {
            return self.conflict_menu(file, conflicts, position, window, cx);
        }
        let tracked = self
            .target_changes(cx)
            .iter()
            .any(|change| change.status != FileStatus::Untracked && checkable(change));
        let stashable = self.target_changes(cx).iter().any(checkable);
        let unversioned = row.as_ref().is_some_and(|row| {
            row.files
                .iter()
                .any(|&index| self.changes[index].status == FileStatus::Untracked)
        });
        let ignorable = matches!(
            row.as_ref().map(|row| &row.key),
            Some(RowKey::File(_)) | Some(RowKey::Dir(_, GroupKind::Unversioned, _))
        ) && unversioned;
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(file.is_some(), tr("Show Diff"), ShowDiff)
                .icon(IconName::Diff)
                .entry_if(
                    file.as_ref()
                        .is_some_and(|file| file.status != FileStatus::Deleted),
                    tr("Jump to Source"),
                    JumpToSource,
                )
                .icon(IconName::ArrowUpRight)
                .separator()
                .entry_if(tracked, tr("Rollback…"), Rollback)
                .icon(IconName::Rollback)
                .entry_if(ignorable, tr("Add to .gitignore"), AddToGitignore)
                .entry_if(unversioned, tr("Delete…"), Delete)
                .icon(IconName::Trash)
                .danger()
                .separator()
                .entry_if(
                    stashable && row.is_some(),
                    tr("Stash Selected Files…"),
                    StashSelectedFiles,
                )
                .icon(IconName::Stash)
                .entry(tr("Stash Changes…"), git::StashChanges)
                .separator()
                .entry_if(row.is_some(), tr("Copy Path"), CopyPath)
                .icon(IconName::Copy)
                .separator()
                .entry(tr("Expand All"), ExpandAll)
                .icon(IconName::ExpandAll)
                .entry(tr("Collapse All"), CollapseAll)
                .icon(IconName::CollapseAll)
                .entry(tr("Refresh"), Refresh)
                .icon(IconName::Refresh)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    /// The menu of a Claude changelist: its diffs, the rollback to the text before Claude, back to
    /// "Changes", the session's chat.
    pub(in crate::ui::commit::panel) fn claude_menu(
        &mut self,
        session: EntityId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = self.selected_file().cloned();
        let group = matches!(
            self.selected_row().map(|row| &row.key),
            Some(RowKey::Group(..))
        );
        // The session's agent names the rollback; without one (a session that left the groups)
        // the entry isn't there.
        let agent_name = self
            .claude_groups
            .agent(session)
            .map(|(_, name)| name.to_string());
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(file.is_some(), tr("Show Diff"), ShowDiff)
                .icon(IconName::Diff)
                .entry_if(file.is_some(), tr("Show Diff with HEAD"), ShowDiffWithHead)
                .entry_if(
                    file.as_ref()
                        .is_some_and(|file| file.status != FileStatus::Deleted),
                    tr("Jump to Source"),
                    JumpToSource,
                )
                .icon(IconName::ArrowUpRight)
                .separator()
                .entry_if(
                    agent_name.is_some(),
                    if group {
                        trf(
                            "Rollback All {0} Changes…",
                            &[&agent_name.as_deref().unwrap_or("")],
                        )
                    } else {
                        trf(
                            "Rollback to Before {0}…",
                            &[&agent_name.as_deref().unwrap_or("")],
                        )
                    },
                    Rollback,
                )
                .icon(IconName::Rollback)
                .entry(tr("Move to Changes"), MoveToChanges)
                .separator()
                .entry(tr("Show Session"), ShowSession(session))
                .icon(IconName::Agents)
                .separator()
                .entry(tr("Stash Selected Files…"), StashSelectedFiles)
                .icon(IconName::Stash)
                .entry(tr("Copy Path"), CopyPath)
                .icon(IconName::Copy)
                .separator()
                .entry(tr("Expand All"), ExpandAll)
                .icon(IconName::ExpandAll)
                .entry(tr("Collapse All"), CollapseAll)
                .icon(IconName::CollapseAll)
                .entry(tr("Refresh"), Refresh)
                .icon(IconName::Refresh)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    /// The menu of conflicted files: Merge…, Accept Yours, Accept Theirs.
    pub(in crate::ui::commit::panel) fn conflict_menu(
        &mut self,
        file: Option<Change>,
        conflicts: Vec<Change>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mergeable = file
            .as_ref()
            .is_some_and(|file| file.conflict.is_none_or(ConflictKind::mergeable));
        let on_disk = file.as_ref().is_some_and(|file| file.path.exists());
        let several = conflicts.len() > 1;
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(mergeable, tr("Merge…"), MergeFile)
                .icon(IconName::Merge)
                .entry(
                    if several {
                        tr("Accept Yours for All")
                    } else {
                        tr("Accept Yours")
                    },
                    AcceptYours,
                )
                .entry(
                    if several {
                        tr("Accept Theirs for All")
                    } else {
                        tr("Accept Theirs")
                    },
                    AcceptTheirs,
                )
                .separator()
                .entry(tr("Resolve Conflicts…"), git::ResolveConflicts)
                .icon(IconName::Warning)
                .separator()
                .entry_if(on_disk, tr("Jump to Source"), JumpToSource)
                .icon(IconName::ArrowUpRight)
                .entry(tr("Copy Path"), CopyPath)
                .icon(IconName::Copy)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    pub(in crate::ui::commit::panel) fn open_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
    }

    /// Closes the menu (if it is still the same one); Esc in it returns focus to the list.
    pub(in crate::ui::commit::panel) fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    /// ⇧F10: the menu for the selected row, below it.
    pub(in crate::ui::commit::panel) fn show_context_menu(
        &mut self,
        _: &ShowContextMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (bounds, offset) = {
            let state = self.scroll.0.borrow();
            (state.base_handle.bounds(), state.base_handle.offset())
        };
        let index = self.selected_index().map_or(0., |index| index as f32 + 1.);
        let position = gpui::point(
            bounds.left() + px(ROW_INSET + 20.),
            bounds.top() + offset.y + px(index * rows::row_height(cx)),
        );
        self.secondary_click(self.selected.clone(), position, window, cx);
    }

    /// The history of recent messages, at the button.
    pub(in crate::ui::commit::panel) fn show_history(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.message_repo(cx) else {
            return;
        };
        let read = cx.background_spawn(async move {
            flux_git::recent_messages(&repo, HISTORY).unwrap_or_default()
        });
        cx.spawn_in(window, async move |this, cx| {
            let messages = read.await;
            this.update_in(cx, |this, window, cx| {
                if messages.is_empty() {
                    let message = tr("No commit messages yet");
                    return this.report(GitEvent::Message(message.into()), cx);
                }
                // Items dispatch to the message field: focus it first.
                window.focus(&this.message.focus_handle(cx));
                let menu = cx.new(|cx| {
                    messages.iter().enumerate().fold(
                        ContextMenu::new(window, cx),
                        |menu, (index, message)| {
                            menu.entry(history_label(message), UseMessage(index))
                        },
                    )
                });
                this.history = messages;
                this.open_menu(menu, position, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
