use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_core::Rope;
use flux_git::{ConflictKind, ConflictSide, FileStatus, RepoState};
use gpui::prelude::*;
use gpui::{
    Action, Animation, AnimationExt, AnyElement, App, ClickEvent, ClipboardItem, Context,
    DismissEvent, Div, DragMoveEvent, Entity, EntityId, EventEmitter, FocusHandle, Focusable,
    FontWeight, MouseButton, MouseDownEvent, Pixels, Point, Render, ScrollStrategy, SharedString,
    Task, UniformListScrollHandle, Window, div, px, uniform_list,
};

use crate::agents::{self, ClaudeStore, ClaudeStoreEvent};
use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::context_menu::ContextMenu;
use crate::base::dialog::Dialog;
use crate::base::icons::{self, IconName, file_icon, folder_icon, icon};
use crate::base::motion::{self, Appear, Disclosure, TransitionExt, unfold_style};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::region_guard;
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::rename::difference;
use crate::editor::{self, Editor};
use crate::git::actions::UseMessage;
use crate::git::api::CommitPanelEvent;
use crate::git::stash_panel::{StashPanel, StashPanelEvent, StashSelected};
use crate::git::ui::commit::panel::{
    AcceptTheirs, AcceptYours, AddToGitignore, BannerAction, Cancel, ClaudeFile, ClaudeGroups,
    ClaudeList, ClaudeTarget, Collapse, CollapseAll, CommitAndPush, CommitChanges, CommitPanel,
    CommitTab, CopyPath, Delete, Expand, ExpandAll, FocusMessage, GenerateCommitMessage, GroupKind,
    Included, JumpToSource, Menu, MergeFile, MessageFile, MoveToChanges, Refresh, RepoLabel,
    Rollback, Row, RowKey, RowKind, SelectFirst, SelectLast, SelectNext, SelectPrevious,
    ShowCommitTab, ShowContextMenu, ShowDiff, ShowDiffWithHead, ShowStashTab, StashSelectedFiles,
    ToggleAmend, ToggleChecked, ToggleGroupByDirectory, aggregate, banner_text, build_rows,
    checkable, chevron, clean_message, confirm_rollback, file_name, follow_rollback, history_label,
    link, merge_commit_problem, message_prompt, open_conflict, partial_content, places,
    restore_originals, row_id, rows_under, run_commit, selection, tab_underline,
};
use crate::git::{self, Change, CheckState, GitEvent, GitStore};
use crate::i18n::{tr, trf, trn};

const HEADER_HEIGHT: f32 = 40.;

/// The toolbar of the active tab, under the tabs.
const TOOLBAR_HEIGHT: f32 = 30.;

const ROW_HEIGHT: f32 = 26.;

/// Rows are inset from the island's edges; the highlight is a rounded box inside the row.
const ROW_INSET: f32 = 6.;

const ROW_PADDING: f32 = 6.;

const INDENT: f32 = 14.;

pub(in crate::git::ui::commit::panel) const CHEVRON_WIDTH: f32 = 16.;

/// Height of the message field.
const MESSAGE_HEIGHT: f32 = 112.;

/// How many recent messages the history offers.
const HISTORY_LIMIT: usize = 20;

/// How many file names a rollback question lists before "and N more".
pub(in crate::git::ui::commit::panel) const LISTED_FILES: usize = 8;

const ROW_GROUP: &str = "commit-row";

/// How many recent subjects show Claude the project's style.
const MESSAGE_EXAMPLES: usize = 10;

/// The model that writes commit messages: quick and cheap.
const MESSAGE_MODEL: &str = "haiku";

/// Rows arriving together unfold one after another, this far apart, at most [`ARRIVAL_CAP`] rows'
/// worth.
const ARRIVAL_STEP: Duration = Duration::from_millis(16);

const ARRIVAL_CAP: usize = 12;

/// One breath of Claude's mark while it writes the message.
const GENERATING_PULSE: Duration = Duration::from_millis(1000);

impl EventEmitter<CommitPanelEvent> for CommitPanel {}

impl CommitPanel {
    pub fn new(
        git: Entity<GitStore>,
        claude: Entity<ClaudeStore>,
        width: ui::LeftIslandWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| Editor::message(tr("Commit Message"), window, cx));
        let stash = cx.new(|cx| StashPanel::new(git.clone(), window, cx));
        let subscriptions = vec![
            cx.observe(&git, |this, _, cx| this.changes_changed(cx)),
            // Not every event: a streaming answer notifies the store with each token.
            cx.subscribe(
                &claude,
                |this, _, event: &ClaudeStoreEvent, cx| match event {
                    ClaudeStoreEvent::SessionAdded(_)
                    | ClaudeStoreEvent::SessionRemoved(_)
                    | ClaudeStoreEvent::FilesChanged(_)
                    | ClaudeStoreEvent::Changed => this.claude_changed(cx),
                    _ => {}
                },
            ),
            // The stash tab's toolbar follows its selection.
            cx.observe(&stash, |_, _, cx| cx.notify()),
            cx.subscribe(&stash, |_, _, event: &StashPanelEvent, cx| match event {
                StashPanelEvent::FocusEditor => cx.emit(CommitPanelEvent::FocusEditor),
            }),
        ];
        let mut panel = Self {
            git,
            tab: CommitTab::Commit,
            tab_places: Rc::default(),
            tab_switched: None,
            stash,
            message,
            message_replaced: None,
            merge_message: None,
            amend: false,
            amend_message: None,
            template_offered: None,
            group_by_directory: true,
            collapsed: HashSet::new(),
            disclosure: Disclosure::default(),
            changes: Vec::new(),
            rows: Vec::new(),
            arrivals: HashMap::new(),
            rows_settled: false,
            selected: None,
            committing: false,
            focus_handle: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            width,
            resizing: false,
            menu: None,
            history: Vec::new(),
            claude,
            claude_lists: Vec::new(),
            chat_read: None,
            claude_groups: ClaudeGroups::default(),
            claude_checked: HashSet::new(),
            generating: None,
            generating_since: None,
            generating_stop: None,
            _subscriptions: subscriptions,
        };
        panel.claude_lists = panel.read_claude_lists(cx);
        panel.claude_groups = ClaudeGroups::build(&panel.claude_lists);
        panel.changes_changed(cx);
        panel
    }

    /// ⌘K: the Commit tab, focus in the message.
    pub fn focus_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_tab(CommitTab::Commit, cx);
        window.focus(&self.message.focus_handle(cx));
    }

    /// ⌘0: focus in the list of the tab shown (the changes, or the stashes); the first row is
    /// selected if nothing is.
    pub fn focus_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == CommitTab::Stash {
            return self.stash.update(cx, |stash, cx| stash.focus(window, cx));
        }
        window.focus(&self.focus_handle);
        if self.selected_index().is_none() && !self.rows.is_empty() {
            self.select_row(0, ScrollStrategy::Top, cx);
        }
    }

    /// The Stash tab, focused (Unstash Changes…).
    pub fn show_stash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_tab(CommitTab::Stash, cx);
        self.stash.update(cx, |stash, cx| stash.focus(window, cx));
    }

    /// Switches the tab. Focus inside the hidden tab moves to the one shown (a hidden element that
    /// keeps focus would take the window's keys away).
    fn switch_tab(&mut self, tab: CommitTab, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        let focused = self.contains_focus(window, cx);
        self.set_tab(tab, cx);
        if focused {
            self.focus_changes(window, cx);
        }
    }

    fn set_tab(&mut self, tab: CommitTab, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.tab_switched = motion::enabled().then(Instant::now);
        self.stash.update(cx, |stash, cx| {
            stash.set_active(tab == CommitTab::Stash, cx)
        });
        cx.notify();
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self.message.focus_handle(cx).contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx))
            || self.stash.read(cx).contains_focus(window, cx)
    }

    // --- The tree ---

    /// The changes changed (git's status, Claude's changelists): the rows are rebuilt, and those
    /// that weren't there before — or were under another node (a file entering a changelist) —
    /// unfold as they arrive, one after another. Not while the status is still coming in: then the
    /// list simply shows.
    fn changes_changed(&mut self, cx: &mut Context<Self>) {
        let before = (self.rows_settled && motion::enabled())
            .then(|| places(&self.rows).into_iter().collect::<HashSet<_>>());
        self.rebuild(cx);
        self.rows_settled = self.status_loaded(cx);
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let Some(before) = before else {
            return;
        };
        let now = Instant::now();
        let arrived = places(&self.rows)
            .into_iter()
            .filter(|place| !before.contains(place));
        for (index, (key, _)) in arrived.enumerate() {
            let delay = motion::stagger(index, ARRIVAL_STEP, ARRIVAL_CAP);
            self.arrivals.insert(key, now + delay);
        }
    }

    /// Git's status is in for every repository.
    fn status_loaded(&self, cx: &App) -> bool {
        let git = self.git.read(cx);
        !git.is_discovering()
            && git
                .repos()
                .iter()
                .all(|repo| repo.status.branch != Default::default())
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let git = self.git.read(cx);
        self.changes = git.changes();
        let repos: Vec<RepoLabel> = git
            .repos()
            .iter()
            .map(|entry| RepoLabel {
                name: entry
                    .repo
                    .work_dir
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                branch: entry.status.branch.label(),
            })
            .collect();
        self.rows = build_rows(
            &self.changes,
            &repos,
            self.group_by_directory,
            &self.collapsed,
            &self.claude_groups,
        );
        self.disclosure
            .rows_changed(|key| rows_under(&self.rows, key));
        self.follow_merge(cx);
        self.follow_template(cx);
        self.check_stopped_sessions(cx);
        // A selected file hidden in a collapsed node: the node is selected; one that went away
        // (committed, rolled back): nothing is.
        if self.selected_index().is_none() {
            self.selected = match self.selected.take() {
                Some(RowKey::File(path)) => self
                    .changes
                    .iter()
                    .position(|change| change.path == path)
                    .and_then(|index| {
                        self.rows
                            .iter()
                            .filter(|row| row.files.contains(&index))
                            .max_by_key(|row| row.depth)
                    })
                    .map(|row| row.key.clone()),
                _ => None,
            };
        }
        cx.notify();
    }

    // --- Claude's changelists ---

    /// The files each session of the window changed (none while Claude Code is off).
    fn read_claude_lists(&self, cx: &App) -> Vec<ClaudeList> {
        if !agents::enabled(cx) {
            return Vec::new();
        }
        self.claude
            .read(cx)
            .sessions()
            .iter()
            .filter_map(|session| {
                let model = session.read(cx);
                let files: Vec<ClaudeFile> = model
                    .model()
                    .changed_files
                    .iter()
                    .map(|file| ClaudeFile {
                        path: file.path.clone(),
                        key: crate::editor::navigation::canonical(&file.path),
                        changed_at: file.changed_at,
                    })
                    .collect();
                (!files.is_empty()).then(|| ClaudeList {
                    session: session.entity_id(),
                    agent_id: model.descriptor().id.to_string(),
                    agent_name: model.descriptor().name.clone(),
                    title: model.title().to_string(),
                    files,
                })
            })
            .collect()
    }

    /// Chats restored but not read yet (lazy chats, release 0.9.0) don't know their changed files:
    /// while the panel is on screen they are read one at a time, and each goes from memory again
    /// unless a chat shows it.
    fn read_unread_chats(&mut self, cx: &mut Context<Self>) {
        if self.chat_read.is_some() || !agents::enabled(cx) {
            return;
        }
        let next = self
            .claude
            .read(cx)
            .sessions()
            .iter()
            .find(|session| session.read(cx).never_read())
            .cloned();
        let Some(session) = next else {
            return;
        };
        let read = session.update(cx, |session, cx| session.read_for_lists(cx));
        self.chat_read = Some(cx.spawn(async move |this, cx| {
            read.await;
            this.update(cx, |this, cx| {
                this.chat_read = None;
                // The next one, if the panel is still on screen.
                cx.notify();
            })
            .ok();
        }));
    }

    /// A session came or went, changed files or its title: the tree follows when the changelists
    /// differ.
    fn claude_changed(&mut self, cx: &mut Context<Self>) {
        let lists = self.read_claude_lists(cx);
        let alive: HashSet<EntityId> = self
            .claude
            .read(cx)
            .sessions()
            .iter()
            .map(|session| session.entity_id())
            .collect();
        self.claude_checked
            .retain(|session| alive.contains(session));
        if lists != self.claude_lists {
            self.claude_lists = lists;
            self.claude_groups = ClaudeGroups::build(&self.claude_lists);
            self.changes_changed(cx);
        } else {
            // The generate button follows `claude`'s state.
            cx.notify();
        }
    }

    /// A session that came without a process (resumed after a restart) may list files committed
    /// since Claude changed them: once git's status is in, those leave its changelist. A session
    /// seen running isn't checked — its newest edit may not be in the status yet.
    fn check_stopped_sessions(&mut self, cx: &mut Context<Self>) {
        if !self.status_loaded(cx) || self.claude_lists.is_empty() {
            return;
        }
        let changed: HashSet<&Path> = self
            .changes
            .iter()
            .map(|change| change.path.as_path())
            .collect();
        let mut forget: Vec<(EntityId, Vec<PathBuf>)> = Vec::new();
        for list in &self.claude_lists {
            if self.claude_checked.contains(&list.session) {
                continue;
            }
            let Some(session) = self.claude.read(cx).session(list.session).cloned() else {
                continue;
            };
            let session = session.read(cx);
            if session.is_loading() {
                continue;
            }
            self.claude_checked.insert(list.session);
            if session.is_started() {
                continue;
            }
            let committed: Vec<PathBuf> = list
                .files
                .iter()
                .filter(|file| {
                    !changed.contains(file.key.as_path()) && !changed.contains(file.path.as_path())
                })
                .map(|file| file.path.clone())
                .collect();
            if !committed.is_empty() {
                forget.push((list.session, committed));
            }
        }
        for (session, paths) in forget {
            self.forget_claude_files(session, &paths, cx);
        }
    }

    /// The files leave a session's changelist (committed, rolled back, moved to "Changes").
    fn forget_claude_files(
        &mut self,
        session: EntityId,
        paths: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        if let Some(session) = self.claude.read(cx).session(session).cloned() {
            session.update(cx, |session, cx| session.forget_changed_files(paths, cx));
        }
    }

    /// The changelist file behind a change: its session and the path as Claude wrote it.
    fn claude_file(&self, change: &Change) -> Option<(EntityId, PathBuf)> {
        let session = self.claude_groups.owner(change)?;
        let list = self
            .claude_lists
            .iter()
            .find(|list| list.session == session)?;
        let file = list
            .files
            .iter()
            .find(|file| file.key == change.path || file.path == change.path)?;
        Some((session, file.path.clone()))
    }

    /// A change's text before Claude: `Some(None)` — Claude created the file; `None` — not a file
    /// of a changelist.
    fn claude_original(&self, change: &Change, cx: &App) -> Option<Option<Arc<str>>> {
        let (session, path) = self.claude_file(change)?;
        let session = self.claude.read(cx).session(session)?.read(cx);
        let file = session.model().changed_file(&path)?;
        Some(file.original.as_deref().map(Arc::from))
    }

    /// Whether the selected row is in a Claude changelist (the session).
    fn selected_claude_session(&self) -> Option<EntityId> {
        match &self.selected_row()?.key {
            RowKey::Group(_, GroupKind::Claude(session))
            | RowKey::Dir(_, GroupKind::Claude(session), _) => Some(*session),
            RowKey::File(_) => {
                let change = self.selected_file()?;
                self.claude_groups.owner(change)
            }
            _ => None,
        }
    }

    /// A merge in progress puts git's message into an empty field (and Amend can't go with it);
    /// when the merge is over, an unedited message goes away.
    fn follow_merge(&mut self, cx: &mut Context<Self>) {
        let merge_message = {
            let git = self.git.read(cx);
            git.repos_in_progress().into_iter().find_map(|repo| {
                let operation = git.operation(repo);
                (operation.state == RepoState::Merging)
                    .then(|| operation.message.clone().unwrap_or_default())
            })
        };
        match merge_message {
            Some(message) => {
                if self.amend {
                    self.amend = false;
                    if self.amend_message.take().as_deref() == Some(self.message_text(cx).as_str())
                    {
                        self.set_message("", cx);
                    }
                }
                if self.merge_message.is_none()
                    && !message.is_empty()
                    && self.message_text(cx).trim().is_empty()
                {
                    self.set_message(&message, cx);
                    self.merge_message = Some(message);
                }
            }
            None => {
                if let Some(message) = self.merge_message.take()
                    && self.message_text(cx) == message
                {
                    self.set_message("", cx);
                }
            }
        }
    }

    /// A plugin's commit message template (API 0.3, part 10.3 — an active task's "TRACK-142 Fix the
    /// sign-in"): it fills an empty field when it comes, changes, or after a commit, and goes away
    /// with its task while unedited, as a merge's message. Not during a merge (its message comes
    /// first) or Amend.
    fn follow_template(&mut self, cx: &mut Context<Self>) {
        if self.merge_message.is_some() || self.amend {
            return;
        }
        let template = self
            .git
            .read(cx)
            .commit_template()
            .map(|template| template.text.clone());
        if template == self.template_offered {
            return;
        }
        let text = self.message_text(cx);
        if text.trim().is_empty() || self.template_offered.as_deref() == Some(text.as_str()) {
            self.set_message(template.as_deref().unwrap_or(""), cx);
        }
        self.template_offered = template;
    }

    /// The field holds the template's text as it was offered: Amend may replace it.
    fn holds_template(&self, cx: &App) -> bool {
        self.template_offered.as_deref() == Some(self.message_text(cx).as_str())
    }

    /// A message generated with Claude starts with the template's prefix ("TRACK-142").
    fn with_template_prefix(&self, message: String, cx: &App) -> String {
        let prefix = self
            .git
            .read(cx)
            .commit_template()
            .and_then(|template| template.prefix.clone());
        match prefix {
            Some(prefix) if !message.starts_with(prefix.as_str()) => format!("{prefix} {message}"),
            _ => message,
        }
    }

    /// Repositories in the middle of a merge: their commit concludes it.
    fn merging_repos(&self, cx: &App) -> Vec<usize> {
        let git = self.git.read(cx);
        git.repos_in_progress()
            .into_iter()
            .filter(|&repo| git.operation(repo).state == RepoState::Merging)
            .collect()
    }

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row.key == *selected)
    }

    fn selected_row(&self) -> Option<&Row> {
        self.selected_index().map(|index| &self.rows[index])
    }

    fn select_row(&mut self, index: usize, strategy: ScrollStrategy, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        self.selected = Some(row.key.clone());
        self.scroll.scroll_to_item(index, strategy);
        cx.notify();
    }

    fn move_selection(
        &mut self,
        to: impl FnOnce(Option<usize>, usize) -> usize,
        cx: &mut Context<Self>,
    ) {
        if self.rows.is_empty() {
            return;
        }
        let current = self.selected_index();
        let index = to(current, self.rows.len()).min(self.rows.len() - 1);
        let strategy = match current {
            Some(current) if index < current => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        self.select_row(index, strategy, cx);
    }

    /// The user opens or closes a node (a click, → / ←, ↵): its chevron turns, the rows it shows
    /// unfold. Expand All and Collapse All don't come here: they simply happen.
    fn set_expanded(&mut self, key: &RowKey, expanded: bool, cx: &mut Context<Self>) {
        self.disclosure.toggled(key.clone(), expanded);
        if expanded {
            self.collapsed.remove(key);
        } else {
            self.collapsed.insert(key.clone());
        }
        self.rebuild(cx);
    }

    /// → : expands a collapsed node; on an expanded one, goes to its first child.
    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = self.rows[index].clone();
        if !row.expandable() {
            return;
        }
        if row.expanded {
            self.select_row(index + 1, ScrollStrategy::Bottom, cx);
        } else {
            self.set_expanded(&row.key, true, cx);
        }
    }

    /// ← : collapses an expanded node; otherwise goes to the parent.
    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = self.rows[index].clone();
        if row.expandable() && row.expanded {
            return self.set_expanded(&row.key, false, cx);
        }
        if let Some(parent) = self.rows[..index].iter().rposition(|r| r.depth < row.depth) {
            self.select_row(parent, ScrollStrategy::Top, cx);
        }
    }

    /// Expand All, or Collapse All down to the groups (and repositories).
    fn set_all_expanded(&mut self, expanded: bool, cx: &mut Context<Self>) {
        self.collapsed.clear();
        self.rebuild(cx);
        if !expanded {
            let nodes: Vec<RowKey> = self
                .rows
                .iter()
                .filter(|row| matches!(row.kind, RowKind::Dir { .. }))
                .map(|row| row.key.clone())
                .collect();
            self.collapsed.extend(nodes);
            self.rebuild(cx);
        }
    }

    // --- Checkboxes ---

    fn row_state(&self, row: &Row, cx: &App) -> CheckState {
        let git = self.git.read(cx);
        aggregate(
            row.files
                .iter()
                .filter_map(|&index| self.changes.get(index))
                .filter(|change| checkable(change))
                .map(|change| git.check_state(change)),
        )
    }

    /// Whether a row has a checkbox: something under it can go into a commit.
    fn row_checkable(&self, row: &Row) -> bool {
        row.files
            .iter()
            .filter_map(|&index| self.changes.get(index))
            .any(checkable)
    }

    /// Clicking a checkbox: a checked node is unchecked, anything else is checked wholly.
    fn toggle_row(&mut self, key: &RowKey, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().find(|row| row.key == *key).cloned() else {
            return;
        };
        let include = self.row_state(&row, cx) != CheckState::Checked;
        let paths: Vec<PathBuf> = row
            .files
            .iter()
            .filter_map(|&index| self.changes.get(index))
            .filter(|change| checkable(change))
            .map(|change| change.path.clone())
            .collect();
        self.git.update(cx, |git, cx| {
            for path in &paths {
                git.set_included(path, include, cx);
            }
        });
    }

    fn toggle_checked(&mut self, _: &ToggleChecked, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(key) = self.selected.clone() {
            self.toggle_row(&key, cx);
        }
    }

    // --- Operations on the selection ---

    /// The changes the operations act on: under the selected row; with nothing selected, the
    /// checked ones.
    fn target_changes(&self, cx: &App) -> Vec<Change> {
        match self.selected_row() {
            Some(row) => row
                .files
                .iter()
                .filter_map(|&index| self.changes.get(index).cloned())
                .collect(),
            None => {
                let git = self.git.read(cx);
                self.changes
                    .iter()
                    .filter(|change| checkable(change))
                    .filter(|change| git.check_state(change) != CheckState::Unchecked)
                    .cloned()
                    .collect()
            }
        }
    }

    fn selected_file(&self) -> Option<&Change> {
        match self.selected_row()? {
            Row {
                kind: RowKind::File { .. },
                files,
                ..
            } => self.changes.get(*files.first()?),
            _ => None,
        }
    }

    /// ↵ / ⌘D: the diff of the selected file (a conflicted one: the merge tool); on a node, ↵
    /// expands or collapses it.
    fn show_diff(&mut self, _: &ShowDiff, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(change) = self.selected_file().cloned() {
            if change.status == FileStatus::Conflicted {
                return open_conflict(&change, window, cx);
            }
            return self.open_diff_of(&change, cx);
        }
        if let Some(row) = self.selected_row().cloned()
            && row.expandable()
        {
            self.set_expanded(&row.key, !row.expanded, cx);
        }
    }

    /// The diff of a change: in a Claude changelist against its text before Claude, otherwise
    /// against HEAD.
    fn open_diff_of(&mut self, change: &Change, cx: &mut Context<Self>) {
        match self.claude_original(change, cx) {
            Some(original) => cx.emit(CommitPanelEvent::OpenClaudeDiff {
                path: change.path.clone(),
                repo: change.repo,
                original,
            }),
            None => cx.emit(CommitPanelEvent::OpenDiff(change.path.clone())),
        }
    }

    /// A file of a Claude changelist against HEAD, as the other files.
    fn show_diff_with_head(
        &mut self,
        _: &ShowDiffWithHead,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(change) = self.selected_file().cloned() {
            cx.emit(CommitPanelEvent::OpenDiff(change.path));
        }
    }

    /// F4: the selected file in its tab.
    fn jump_to_source(&mut self, _: &JumpToSource, _: &mut Window, cx: &mut Context<Self>) {
        let Some(change) = self.selected_file().cloned() else {
            return;
        };
        if change.status == FileStatus::Deleted {
            let message = trf("“{0}” is deleted", &[&file_name(&change.path)]);
            return self.report(GitEvent::Message(message.into()), cx);
        }
        cx.emit(CommitPanelEvent::OpenFile(change.path));
    }

    /// ⌥⌘Z: rolls back the selected changes (the checked ones, with nothing selected), after a
    /// question. Conflicted files are resolved, not rolled back.
    fn rollback(&mut self, _: &Rollback, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_claude_session().is_some() {
            return self.rollback_claude(window, cx);
        }
        let changes: Vec<Change> = self
            .target_changes(cx)
            .into_iter()
            .filter(checkable)
            .collect();
        let this = cx.weak_entity();
        confirm_rollback(self.git.clone(), changes, window, cx, move |removed, cx| {
            this.update(cx, |_, cx| cx.emit(CommitPanelEvent::Removed(removed)))
                .ok();
        });
    }

    /// The selected files of a Claude changelist: each with its session, Claude's path and its
    /// text before Claude.
    fn selected_claude_files(&self, cx: &App) -> Vec<ClaudeTarget> {
        let Some(row) = self.selected_row() else {
            return Vec::new();
        };
        row.files
            .iter()
            .filter_map(|&index| self.changes.get(index))
            .filter_map(|change| {
                let (session, path) = self.claude_file(change)?;
                let original = self.claude_original(change, cx)?;
                Some(ClaudeTarget {
                    change: change.clone(),
                    session,
                    path,
                    original,
                })
            })
            .collect()
    }

    /// ⌥⌘Z in a Claude changelist: the selected files get their text before Claude (a file Claude
    /// created goes to the Trash), after a question; open documents follow (one undoable edit,
    /// saved) and the files leave the changelist.
    fn rollback_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets = self.selected_claude_files(cx);
        if targets.is_empty() {
            return;
        }
        let created = targets.iter().any(|target| target.original.is_none());
        // The session's agent names the changes (a selected file's session is one of the groups).
        let Some(agent_name) = targets
            .first()
            .and_then(|t| self.claude_groups.agent(t.session))
            .map(|(_, name)| name.to_string())
        else {
            return;
        };
        let question = match targets.as_slice() {
            [target] => trf(
                "Roll back {0}'s changes in “{1}”?",
                &[&agent_name, &file_name(&target.change.path)],
            ),
            _ => trf(
                "Roll back {0}'s changes {1}?",
                &[
                    &agent_name,
                    &trn(targets.len(), "in {n} file", "in {n} files"),
                ],
            ),
        };
        let mut message = trf(
            "The files get back their text from before {0} changed them.",
            &[&agent_name],
        );
        if created {
            message.push(' ');
            message.push_str(&trf(
                "Files {0} created are moved to the Trash.",
                &[&agent_name],
            ));
        }
        let mut files = targets
            .iter()
            .take(LISTED_FILES)
            .map(|target| target.change.relative.clone())
            .collect::<Vec<_>>()
            .join("\n");
        if targets.len() > LISTED_FILES {
            files.push('\n');
            files.push_str(&trf("and {0} more", &[&(targets.len() - LISTED_FILES)]));
        }
        let answer = Dialog::warning(question)
            .message(message)
            .details(files)
            .danger(tr("Rollback"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            let jobs: Vec<(PathBuf, Option<Arc<str>>)> = targets
                .iter()
                .map(|target| (target.change.path.clone(), target.original.clone()))
                .collect();
            let errors = cx
                .background_spawn(async move { restore_originals(&jobs) })
                .await;
            this.update(cx, |this, cx| {
                let changes: Vec<Change> =
                    targets.iter().map(|target| target.change.clone()).collect();
                let removed = follow_rollback(&this.git, &changes, cx);
                let mut by_session: Vec<(EntityId, Vec<PathBuf>)> = Vec::new();
                for target in &targets {
                    match by_session.iter_mut().find(|(id, _)| *id == target.session) {
                        Some((_, paths)) => paths.push(target.path.clone()),
                        None => by_session.push((target.session, vec![target.path.clone()])),
                    }
                }
                for (session, paths) in by_session {
                    this.forget_claude_files(session, &paths, cx);
                }
                this.git.update(cx, |git, cx| git.refresh(cx));
                let notification = if errors.is_empty() {
                    Notification::success(match changes.as_slice() {
                        [change] => trf(
                            "Rolled back {0}'s changes: {1}",
                            &[&agent_name, &file_name(&change.path)],
                        ),
                        _ => trf(
                            "Rolled back {0}'s changes in {1}",
                            &[&agent_name, &trn(changes.len(), "{n} file", "{n} files")],
                        ),
                    })
                } else {
                    Notification::error(trf("Couldn't roll back {0}'s changes", &[&agent_name]))
                        .body(errors.join("\n"))
                };
                this.git.update(cx, |git, cx| git.notify(notification, cx));
                if !removed.is_empty() {
                    cx.emit(CommitPanelEvent::Removed(removed));
                }
            })
            .ok();
        })
        .detach();
    }

    /// "Move to Changes": the selected files leave their Claude changelist.
    fn move_to_changes(&mut self, _: &MoveToChanges, _: &mut Window, cx: &mut Context<Self>) {
        let targets = self.selected_claude_files(cx);
        let mut by_session: Vec<(EntityId, Vec<PathBuf>)> = Vec::new();
        for target in targets {
            match by_session.iter_mut().find(|(id, _)| *id == target.session) {
                Some((_, paths)) => paths.push(target.path),
                None => by_session.push((target.session, vec![target.path])),
            }
        }
        for (session, paths) in by_session {
            self.forget_claude_files(session, &paths, cx);
        }
    }

    /// ⌘⌫ on unversioned files: to the Trash, after a question. Tracked files are rolled back
    /// instead (as in JetBrains IDEs, Delete doesn't touch history).
    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = self
            .target_changes(cx)
            .into_iter()
            .filter(|change| change.status == FileStatus::Untracked)
            .map(|change| change.path)
            .collect();
        if paths.is_empty() {
            return;
        }
        let question = match paths.as_slice() {
            [path] => trf("Move “{0}” to Trash?", &[&file_name(path)]),
            _ => trf(
                "Move {0} to Trash?",
                &[&trn(paths.len(), "{n} file", "{n} files")],
            ),
        };
        let answer = Dialog::warning(question)
            .message(tr("You can restore it from the Trash."))
            .danger(tr("Move to Trash"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            let trashed = paths.clone();
            let result = cx
                .background_spawn(async move { flux_fs::trash(&trashed) })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    this.git.update(cx, |git, cx| git.refresh(cx));
                    cx.emit(CommitPanelEvent::Removed(paths));
                }
                Err(err) => {
                    let notification = Notification::error(tr("Couldn't move to Trash"))
                        .body(err.to_string())
                        .group(NotificationGroup::Files);
                    this.git.update(cx, |git, cx| git.notify(notification, cx))
                }
            })
            .ok();
        })
        .detach();
    }

    /// The selected file's (or node's) absolute path to the clipboard.
    fn copy_path(&mut self, _: &CopyPath, _: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row() else {
            return;
        };
        let path = match &row.key {
            RowKey::File(path) => Some(path.clone()),
            RowKey::Dir(repo, _, relative) => {
                self.repo_dir(*repo, cx).map(|dir| dir.join(relative))
            }
            RowKey::Group(repo, _) | RowKey::Repo(repo) => self.repo_dir(*repo, cx),
        };
        if let Some(path) = path {
            cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
        }
    }

    fn repo_dir(&self, repo: usize, cx: &App) -> Option<PathBuf> {
        let git = self.git.read(cx);
        git.repos()
            .get(repo)
            .map(|entry| entry.repo.work_dir.clone())
    }

    /// Adds the selected unversioned file, or directory, to `.gitignore`.
    fn add_to_gitignore(&mut self, _: &AddToGitignore, _: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row().cloned() else {
            return;
        };
        let path = match &row.key {
            RowKey::File(path) => path.clone(),
            RowKey::Dir(repo, GroupKind::Unversioned, relative) => {
                let Some(dir) = self.repo_dir(*repo, cx) else {
                    return;
                };
                dir.join(relative)
            }
            _ => return,
        };
        let name = file_name(&path);
        let task = self
            .git
            .update(cx, |git, cx| git.add_to_gitignore(&path, cx));
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                let notification = match result {
                    Ok(()) => Notification::success(trf("Added to .gitignore: {0}", &[&name])),
                    Err(err) => Notification::error(tr("Couldn't add to .gitignore")).body(err),
                };
                this.git.update(cx, |git, cx| {
                    git.refresh(cx);
                    git.notify(notification, cx)
                });
            })
            .ok();
        })
        .detach();
    }

    fn report(&mut self, event: GitEvent, cx: &mut Context<Self>) {
        self.git.update(cx, |git, cx| git.report(event, cx));
    }

    // --- Conflicts ---

    /// The conflicted files under the selected row.
    fn selected_conflicts(&self) -> Vec<Change> {
        self.selected_row()
            .map(|row| {
                row.files
                    .iter()
                    .filter_map(|&index| self.changes.get(index))
                    .filter(|change| change.status == FileStatus::Conflicted)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Merge…: the merge tool for the selected conflicted file.
    fn merge_file(&mut self, _: &MergeFile, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(change) = self.selected_file().cloned()
            && change.status == FileStatus::Conflicted
        {
            open_conflict(&change, window, cx);
        }
    }

    /// Accept Yours / Accept Theirs: the selected conflicted files take one side whole.
    fn accept(&mut self, side: ConflictSide, cx: &mut Context<Self>) {
        let conflicts = self.selected_conflicts();
        let Some(first) = conflicts.first() else {
            return;
        };
        let repo = first.repo;
        let paths: Vec<String> = conflicts
            .iter()
            .filter(|change| change.repo == repo)
            .map(|change| change.relative.clone())
            .collect();
        let count = paths.len();
        let name = file_name(&first.path);
        let git = self.git.clone();
        let task = git.update(cx, |git, cx| git.accept_side(repo, paths, side, cx));
        cx.spawn(async move |_, cx| {
            let result = task.await;
            git.update(cx, |git, cx| match result {
                Ok(()) => {
                    let what = match count {
                        1 => name,
                        _ => trn(count, "{n} file", "{n} files"),
                    };
                    let message = match side {
                        ConflictSide::Ours => trf("Resolved {0}: kept yours", &[&what]),
                        ConflictSide::Theirs => trf("Resolved {0}: took theirs", &[&what]),
                    };
                    git.notify(Notification::success(message), cx)
                }
                Err(err) => git.notify_error(tr("Couldn't resolve the conflict"), &err, cx),
            })
            .ok();
        })
        .detach();
    }

    /// Stash Selected Files…: the Stash Changes dialog for the files under the selected row.
    fn stash_selected(
        &mut self,
        _: &StashSelectedFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changes: Vec<Change> = self
            .target_changes(cx)
            .into_iter()
            .filter(checkable)
            .collect();
        let Some(first) = changes.first() else {
            return;
        };
        let repo = first.repo;
        let mut paths = Vec::new();
        for change in changes.iter().filter(|change| change.repo == repo) {
            paths.push(change.relative.clone());
            // A rename takes its old path along.
            if let Some(orig) = change.orig_path.as_deref()
                && let Some(relative) = self
                    .git
                    .read(cx)
                    .repos()
                    .get(repo)
                    .and_then(|entry| entry.repo.relative(orig))
            {
                paths.push(relative);
            }
        }
        let untracked = changes
            .iter()
            .any(|change| change.repo == repo && change.status == FileStatus::Untracked);
        window.dispatch_action(
            Box::new(StashSelected {
                repo,
                paths,
                untracked,
            }),
            cx,
        );
    }

    // --- Mouse and menus ---

    fn click_row(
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
    fn secondary_click(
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
                .entry_if(
                    file.as_ref()
                        .is_some_and(|file| file.status != FileStatus::Deleted),
                    tr("Jump to Source"),
                    JumpToSource,
                )
                .separator()
                .entry_if(tracked, tr("Rollback…"), Rollback)
                .entry_if(ignorable, tr("Add to .gitignore"), AddToGitignore)
                .entry_if(unversioned, tr("Delete…"), Delete)
                .separator()
                .entry_if(
                    stashable && row.is_some(),
                    tr("Stash Selected Files…"),
                    StashSelectedFiles,
                )
                .entry(tr("Stash Changes…"), git::StashChanges)
                .separator()
                .entry_if(row.is_some(), tr("Copy Path"), CopyPath)
                .separator()
                .entry(tr("Expand All"), ExpandAll)
                .entry(tr("Collapse All"), CollapseAll)
                .entry(tr("Refresh"), Refresh)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    /// The menu of a Claude changelist: its diffs, the rollback to the text before Claude, back to
    /// "Changes", the session's chat.
    fn claude_menu(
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
                .entry_if(file.is_some(), tr("Show Diff with HEAD"), ShowDiffWithHead)
                .entry_if(
                    file.as_ref()
                        .is_some_and(|file| file.status != FileStatus::Deleted),
                    tr("Jump to Source"),
                    JumpToSource,
                )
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
                .entry(tr("Move to Changes"), MoveToChanges)
                .separator()
                .entry(tr("Show Session"), agents::ShowSession(session))
                .separator()
                .entry(tr("Stash Selected Files…"), StashSelectedFiles)
                .entry(tr("Copy Path"), CopyPath)
                .separator()
                .entry(tr("Expand All"), ExpandAll)
                .entry(tr("Collapse All"), CollapseAll)
                .entry(tr("Refresh"), Refresh)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    /// The menu of conflicted files: Merge…, Accept Yours, Accept Theirs.
    fn conflict_menu(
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
                .separator()
                .entry_if(on_disk, tr("Jump to Source"), JumpToSource)
                .entry(tr("Copy Path"), CopyPath)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    fn open_menu(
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
    fn close_menu(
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
    fn show_context_menu(
        &mut self,
        _: &ShowContextMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (bounds, offset) = {
            let state = self.scroll.0.borrow();
            (state.base_handle.bounds(), state.base_handle.offset())
        };
        let (index, depth) = self
            .selected_index()
            .map(|index| (index as f32 + 1., self.rows[index].depth))
            .unwrap_or((0., 0));
        let position = gpui::point(
            bounds.left() + px(ROW_INSET + ROW_PADDING + depth as f32 * INDENT + CHEVRON_WIDTH),
            bounds.top() + offset.y + px(index * ROW_HEIGHT),
        );
        self.secondary_click(self.selected.clone(), position, window, cx);
    }

    /// The history of recent messages, at the button.
    fn show_history(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.message_repo(cx) else {
            return;
        };
        let read = cx.background_spawn(async move {
            flux_git::recent_messages(&repo, HISTORY_LIMIT).unwrap_or_default()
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

    // --- The message ---

    fn message_text(&self, cx: &App) -> String {
        self.message.read(cx).document.text().to_string()
    }

    /// Puts a message into the field (Amend, the history, a merge's message): one undoable edit,
    /// and the field shows its start (a long first line doesn't leave it scrolled to its end). The
    /// new text fades in (typing never comes here).
    pub(crate) fn set_message(&mut self, text: &str, cx: &mut Context<Self>) {
        let replaced = self.message.update(cx, |editor, cx| {
            let new = Rope::from_str(text);
            let Some((range, text)) = difference(editor.document.text(), &new) else {
                return false;
            };
            editor.replace_ranges(vec![(range, text)], cx);
            editor
                .document
                .set_selection(flux_core::Selection::point(0));
            editor.scroll = gpui::point(0., 0.);
            editor.autoscroll = None;
            cx.notify();
            true
        });
        if replaced && motion::enabled() {
            self.message_replaced = Some(Instant::now());
            cx.notify();
        }
    }

    /// The repository whose history and last commit the message field uses: of the first checked
    /// change, otherwise the first repository.
    fn message_repo(&self, cx: &App) -> Option<flux_git::Repo> {
        let git = self.git.read(cx);
        let repo = self
            .changes
            .iter()
            .find(|change| git.check_state(change) != CheckState::Unchecked)
            .map(|change| change.repo)
            .unwrap_or(0);
        git.repos().get(repo).map(|entry| entry.repo.clone())
    }

    /// Amend on: the last commit's message comes into an empty field. Off: it goes away again,
    /// unless it was edited. Not while a merge is in progress: its commit concludes the merge.
    fn toggle_amend(&mut self, cx: &mut Context<Self>) {
        if !self.amend && !self.merging_repos(cx).is_empty() {
            let message = tr("A merge is in progress: commit it instead of amending");
            return self.report(GitEvent::Message(message.into()), cx);
        }
        self.amend = !self.amend;
        cx.notify();
        if !self.amend {
            if self.amend_message.take().as_deref() == Some(self.message_text(cx).as_str()) {
                self.set_message("", cx);
                // The template comes back into the emptied field.
                self.template_offered = None;
                self.follow_template(cx);
            }
            return;
        }
        // An unedited template gives way to the last commit's message.
        if !self.message_text(cx).trim().is_empty() && !self.holds_template(cx) {
            return;
        }
        let Some(repo) = self.message_repo(cx) else {
            return;
        };
        let read = cx.background_spawn(async move { flux_git::head_message(&repo) });
        cx.spawn(async move |this, cx| {
            let Ok(Some(message)) = read.await else {
                return;
            };
            this.update(cx, |this, cx| {
                let free = this.message_text(cx).trim().is_empty() || this.holds_template(cx);
                if this.amend && free {
                    this.set_message(&message, cx);
                    this.amend_message = Some(message);
                }
            })
            .ok();
        })
        .detach();
    }

    // --- The message an agent writes ---

    /// Whether the default enabled agent can write a commit message.
    fn can_generate(&self, cx: &App) -> bool {
        let store = self.claude.read(cx);
        agents::enabled(cx) && store.is_ready(cx) && store.factory().capabilities().one_shot_ask
    }

    /// "Write with <Agent>": the checked changes as they would be committed (partly checked files
    /// with their checked hunks, open documents with their unsaved text) and the repository's
    /// recent subjects go to the default agent's one-shot ask; the answer replaces the message,
    /// one undoable edit. A second click stops it.
    fn generate_message(&mut self, cx: &mut Context<Self>) {
        if self.generating.take().is_some() {
            if let Some(stop) = self.generating_stop.take() {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            return cx.notify();
        }
        let factory = self.claude.read(cx).factory().clone();
        let agent_id = factory.descriptor().id.to_string();
        let agent_name = factory.descriptor().name.clone();
        // Country check: only where the policy allows this agent.
        match crate::base::region_guard::gate_for(&agent_id, true, cx) {
            crate::base::region_guard::Gate::Go => {}
            crate::base::region_guard::Gate::Wait => {
                let this = cx.weak_entity();
                let name = agent_name.clone();
                return crate::base::region_guard::wait_for(&agent_id, cx, move |outcome, cx| {
                    this.update(cx, |this, cx| match outcome {
                        Ok(()) => this.generate_message(cx),
                        Err(refusal) => this.message_refused(&name, &refusal, cx),
                    })
                    .ok();
                });
            }
            crate::base::region_guard::Gate::Refuse(refusal) => {
                return self.message_refused(&agent_name, &refusal, cx);
            }
        }
        if !self.can_generate(cx) {
            let message = trf("{0} isn't ready", &[&agent_name]);
            return self.report(GitEvent::Message(message.into()), cx);
        }
        let agent_settings = crate::base::agent_registry::agent_settings(&agent_id, cx);
        let items: Vec<(Change, bool)> = {
            let git = self.git.read(cx);
            self.changes
                .iter()
                .filter(|change| checkable(change))
                .map(|change| (change, git.check_state(change)))
                .filter(|(_, state)| *state != CheckState::Unchecked)
                .map(|(change, state)| (change.clone(), state == CheckState::Partial))
                .collect()
        };
        if items.is_empty() {
            return self.report(GitEvent::Message(tr("No changes are checked").into()), cx);
        }
        let Some(repo) = self.message_repo(cx) else {
            return;
        };
        // The commit saves open documents first: the message follows their unsaved text.
        let open: HashMap<PathBuf, String> = self
            .git
            .read(cx)
            .editors()
            .iter()
            .filter_map(|editor| {
                let document = &editor.read(cx).document;
                let path = document.path().filter(|_| document.is_modified())?;
                Some((path.to_path_buf(), document.text().to_string()))
            })
            .collect();
        let bases: Vec<Task<Option<Arc<str>>>> = items
            .iter()
            .map(|(change, _)| {
                if change.status == FileStatus::Untracked {
                    Task::ready(None)
                } else {
                    self.git
                        .update(cx, |git, cx| git.base_text(&change.path, cx))
                }
            })
            .collect();
        let stop = crate::base::region_guard::stop_flag_for(factory.descriptor().id.as_str(), cx);
        self.generating_stop = Some(stop.clone());
        self.generating_since = Some(Instant::now());
        self.generating = Some(cx.spawn(async move |this, cx| {
            let mut files = Vec::new();
            for ((change, partial), base) in items.into_iter().zip(bases) {
                let base = base.await.map(|base| base.to_string()).unwrap_or_default();
                let current = match open.get(&change.path) {
                    Some(text) => text.clone(),
                    None => {
                        let path = change.path.clone();
                        cx.background_spawn(async move {
                            std::fs::read_to_string(&path).unwrap_or_default()
                        })
                        .await
                    }
                };
                let new = if partial {
                    let path = change.path.clone();
                    this.update(cx, |this, cx| {
                        let git = this.git.read(cx);
                        partial_content(&base, &current, |hunk| git.is_hunk_included(&path, hunk))
                    })
                    .unwrap_or(current)
                } else {
                    current
                };
                files.push(MessageFile {
                    relative: change.relative,
                    status: change.status,
                    old: base,
                    new,
                });
            }
            let answer = cx
                .background_spawn(async move {
                    let subjects =
                        flux_git::recent_messages(&repo, MESSAGE_EXAMPLES).unwrap_or_default();
                    let prompt = message_prompt(&files, &subjects);
                    let model =
                        (factory.descriptor().id.as_str() == "claude").then_some(MESSAGE_MODEL);
                    factory.ask(&agent_settings, &repo.work_dir, &prompt, model, &stop)
                })
                .await;
            this.update(cx, |this, cx| {
                this.generating = None;
                this.generating_stop = None;
                // Stopped by the country check: it tells why itself.
                if let Some(refusal) = region_guard::verdict_for(&agent_id, cx).refusal()
                    && matches!(answer, Err(flux_agent::AgentError::Stopped))
                {
                    return this.message_refused(&agent_name, &refusal, cx);
                }
                let failure = match answer.map(|text| clean_message(&text)) {
                    Ok(message) if !message.is_empty() => {
                        let message = this.with_template_prefix(message, cx);
                        this.set_message(&message, cx);
                        None
                    }
                    Ok(_) => Some(trf("{0}'s answer was empty", &[&agent_name])),
                    Err(err) => Some(err.to_string()),
                };
                if let Some(failure) = failure {
                    let notification = Notification::error(trf(
                        "{0} couldn't write the commit message",
                        &[&agent_name],
                    ))
                    .body(failure);
                    this.git.update(cx, |git, cx| git.notify(notification, cx));
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The country check blocks the agent: no commit message.
    fn message_refused(
        &mut self,
        agent_name: &str,
        refusal: &crate::base::region_guard::Refusal,
        cx: &mut Context<Self>,
    ) {
        let notification =
            Notification::error(trf("{0} couldn't write the commit message", &[&agent_name]))
                .body(refusal.message_for(agent_name))
                .action(tr("Check Again"), crate::base::region_guard::CheckCountry);
        self.git.update(cx, |git, cx| git.notify(notification, cx));
        cx.notify();
    }

    // --- Commit ---

    /// Commits the checked changes of every repository with the message; with `push`, the push
    /// dialog opens after. Open documents of the committed files are saved first.
    fn commit(&mut self, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.committing {
            return;
        }
        let message = self.message_text(cx);
        if message.trim().is_empty() {
            self.report(GitEvent::Message(tr("Enter a commit message").into()), cx);
            return self.focus_message(window, cx);
        }
        let merging = self.merging_repos(cx);
        let problem = {
            let git = self.git.read(cx);
            let states: Vec<CheckState> = self
                .changes
                .iter()
                .map(|change| git.check_state(change))
                .collect();
            merge_commit_problem(&self.changes, &states, &merging)
        };
        if let Some(problem) = problem {
            return self.report(GitEvent::Message(problem.into()), cx);
        }
        let (included, editors) = {
            let git = self.git.read(cx);
            let included: Vec<Included> = self
                .changes
                .iter()
                .filter(|change| checkable(change))
                .map(|change| (change, git.check_state(change)))
                .filter(|(_, state)| *state != CheckState::Unchecked)
                .map(|(change, state)| Included {
                    change: change.clone(),
                    partial: state == CheckState::Partial,
                    // A rename commits the removal of the old path too.
                    orig_relative: change
                        .orig_path
                        .as_deref()
                        .and_then(|orig| git.repos().get(change.repo)?.repo.relative(orig)),
                })
                .collect();
            (included, git.editors())
        };
        // A merge whose result is HEAD's tree still needs its commit.
        if included.is_empty() && merging.is_empty() {
            return self.report(GitEvent::Message(tr("No changes are checked").into()), cx);
        }
        let paths: HashSet<PathBuf> = included
            .iter()
            .map(|item| item.change.path.clone())
            .collect();
        let to_save: Vec<Entity<Editor>> = editors
            .into_iter()
            .filter(|editor| {
                let document = &editor.read(cx).document;
                document.is_modified() && document.path().is_some_and(|path| paths.contains(path))
            })
            .collect();
        let saves: Vec<Task<bool>> = to_save
            .into_iter()
            .map(|editor| editor.update(cx, |editor, cx| editor.save(cx)))
            .collect();
        let bases: Vec<(PathBuf, Task<Option<std::sync::Arc<str>>>)> = included
            .iter()
            .filter(|item| item.partial)
            .map(|item| {
                let path = item.change.path.clone();
                let base = self.git.update(cx, |git, cx| git.base_text(&path, cx));
                (path, base)
            })
            .collect();
        // Wholly committed files leave their Claude changelist: Claude's next edit starts anew.
        let claude_committed: Vec<(EntityId, PathBuf)> = included
            .iter()
            .filter(|item| !item.partial)
            .filter_map(|item| self.claude_file(&item.change))
            .collect();
        self.committing = true;
        cx.notify();
        let amend = self.amend && merging.is_empty();
        cx.spawn_in(window, async move |this, cx| {
            let outcome =
                run_commit(&this, included, merging, saves, bases, message, amend, cx).await;
            this.update(cx, |this, cx| {
                this.committing = false;
                match outcome {
                    Ok((count, summary)) => {
                        for (session, path) in claude_committed {
                            this.forget_claude_files(session, &[path], cx);
                        }
                        this.set_message("", cx);
                        this.amend = false;
                        this.amend_message = None;
                        this.merge_message = None;
                        // The next commit of the task gets the template again.
                        this.template_offered = None;
                        this.follow_template(cx);
                        let files = trn(count, "{n} file", "{n} files");
                        let title = trf("Committed {0}", &[&files]);
                        let notification = Notification::success(title).body(summary);
                        this.git.update(cx, |git, cx| git.notify(notification, cx));
                        if push {
                            cx.emit(CommitPanelEvent::Push);
                        }
                    }
                    // A commit that didn't happen is an outcome, not a hint: a card.
                    Err(GitEvent::Message(message)) => {
                        let notification = Notification::warning(message);
                        this.git.update(cx, |git, cx| git.notify(notification, cx))
                    }
                    Err(event) => this.report(event, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // --- Rendering ---

    /// The tabs: "Commit" and "Stash", as the tool window tabs of JetBrains IDEs. The active one is
    /// underlined with the accent; the underline glides to the tab chosen ([`motion::SMOOTH`]).
    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let places = self.tab_places.clone();
        let active_place = places.get(self.tab);
        let tab =
            |id: &'static str, label: &'static str, tab: CommitTab, cx: &mut Context<Self>| {
                let active = self.tab == tab;
                let group = SharedString::from(format!("{id}-group"));
                div()
                    .id(id)
                    .group(group.clone())
                    .relative()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(places.measure(tab))
                    .child(
                        ui::section_label(label, ui)
                            // An id: the hover color fades.
                            .id(SharedString::from(format!("{id}-label")))
                            .when(active, |label| label.text_color(ui.foreground))
                            .when(!active, |label| {
                                label.group_hover(group.clone(), move |style| {
                                    style.text_color(ui.text_muted)
                                })
                            }),
                    )
                    // Until the tabs are measured (the first frame), the underline sits in the tab.
                    .when(active && active_place.is_none(), |element| {
                        element.child(tab_underline(ui).left_0().right_0())
                    })
                    // A click on a tab is a move into it: its list takes focus.
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_tab(tab, cx);
                        this.focus_changes(window, cx);
                    }))
            };
        let underline = active_place.map(|place| {
            tab_underline(ui).with_transition(
                "commit-tab-underline",
                place,
                motion::SMOOTH,
                |line, (left, width)| line.left(px(left)).w(px(width)),
            )
        });
        div()
            .flex_none()
            .relative()
            .h(px(HEADER_HEIGHT))
            .pl(px(ROW_INSET + ROW_PADDING + 2.))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_4()
            .child(places.measure_origin())
            .child(tab(
                "commit-tab-commit",
                tr("Commit"),
                CommitTab::Commit,
                cx,
            ))
            .child(tab("commit-tab-stash", tr("Stash"), CommitTab::Stash, cx))
            .children(underline)
    }

    /// The toolbar of the tab shown, under the tabs.
    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let bar = div()
            .flex_none()
            .h(px(TOOLBAR_HEIGHT))
            .pl(px(ROW_INSET + 2.))
            .pr(px(ROW_INSET))
            .flex()
            .items_center();
        if self.tab == CommitTab::Stash {
            return bar.child(self.stash.read(cx).toolbar(window, cx));
        }
        let ui = Theme::ui(cx);
        let button = |id: &'static str,
                      name: IconName,
                      label: &'static str,
                      action: Box<dyn Action>,
                      on: Option<bool>| {
            let keys = ui::shortcut_in(action.as_ref(), &self.focus_handle, window, cx);
            let button = match on {
                Some(on) => ui::toggle_button(id, name, on, ui),
                None => ui::icon_button(id, name, ui),
            };
            let focus = self.focus_handle.clone();
            button
                .tooltip(ui::tooltip(label, keys))
                .on_click(move |_, window, cx| {
                    window.focus(&focus);
                    window.dispatch_action(action.boxed_clone(), cx)
                })
        };
        bar.gap_0p5()
            .child(button(
                "commit-refresh",
                IconName::Refresh,
                tr("Refresh"),
                Box::new(Refresh),
                None,
            ))
            .child(button(
                "commit-rollback",
                IconName::Rollback,
                tr("Rollback…"),
                Box::new(Rollback),
                None,
            ))
            .child(button(
                "commit-diff",
                IconName::Diff,
                tr("Show Diff"),
                Box::new(ShowDiff),
                None,
            ))
            .child(div().w_1())
            .child(button(
                "commit-group",
                IconName::Folder,
                tr("Group by Directory"),
                Box::new(ToggleGroupByDirectory),
                Some(self.group_by_directory),
            ))
            .child(button(
                "commit-expand",
                IconName::ExpandAll,
                tr("Expand All"),
                Box::new(ExpandAll),
                None,
            ))
            .child(button(
                "commit-collapse",
                IconName::CollapseAll,
                tr("Collapse All"),
                Box::new(CollapseAll),
                None,
            ))
    }

    /// A banner per repository in the middle of an operation: what is going on (merging,
    /// rebasing 2/5…), its conflicts, and Continue / Skip / Abort.
    fn render_banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let several = git.repos().len() > 1;
        let mut banners = Vec::new();
        for repo in git.repos_in_progress() {
            let operation = git.operation(repo);
            let refs = git.refs(repo);
            let current = git
                .repos()
                .get(repo)
                .and_then(|entry| entry.status.branch.label())
                .unwrap_or_else(|| tr("HEAD").to_string());
            let Some((text, actions)) = banner_text(&operation, &current, |oid| {
                refs.name_of(oid).map(str::to_string)
            }) else {
                continue;
            };
            let text = if several {
                format!("{} · {text}", git.repo_name(repo))
            } else {
                text
            };
            let conflicts = self
                .changes
                .iter()
                .filter(|change| change.repo == repo && change.status == FileStatus::Conflicted)
                .count();
            let color = if conflicts > 0 {
                ui.vcs_conflict
            } else {
                ui.warning
            };
            let detail: AnyElement = if conflicts > 0 {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(ui.vcs_conflict).child(trn(
                        conflicts,
                        "{n} conflict",
                        "{n} conflicts",
                    )))
                    .child(
                        link(("banner-resolve", repo), tr("Resolve…"), ui.accent_text, ui)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(git::ResolveConflicts), cx)
                            }),
                    )
                    .into_any_element()
            } else if operation.state == RepoState::Merging {
                div()
                    .text_color(ui.text_muted)
                    .child(tr("Commit to finish the merge"))
                    .into_any_element()
            } else {
                div().into_any_element()
            };
            let buttons = actions.into_iter().map(|action| {
                let (label, id, color, enabled, dispatch): (&str, usize, _, bool, Box<dyn Action>) =
                    match action {
                        BannerAction::Continue => (
                            tr("Continue"),
                            0,
                            ui.accent_text,
                            conflicts == 0,
                            Box::new(git::ContinueRepoOperation { repo }),
                        ),
                        BannerAction::Skip => (
                            tr("Skip"),
                            1,
                            ui.text_muted,
                            true,
                            Box::new(git::SkipRepoCommit { repo }),
                        ),
                        BannerAction::Abort => (
                            tr("Abort"),
                            2,
                            ui.text_muted,
                            true,
                            Box::new(git::AbortRepoOperation { repo }),
                        ),
                    };
                link(("banner-action", repo * 4 + id), label, color, ui)
                    .when(!enabled, |link| {
                        link.opacity(0.45)
                            .tooltip(ui::tooltip(tr("Resolve the conflicts first"), None))
                    })
                    .when(enabled, |link| {
                        link.on_click(move |_, window, cx| {
                            window.dispatch_action(dispatch.boxed_clone(), cx)
                        })
                    })
            });
            banners.push(
                div()
                    .flex_none()
                    .mx(px(ROW_INSET))
                    .mb_1p5()
                    .px_2()
                    .py_1p5()
                    .flex()
                    .gap_2()
                    .rounded(px(RADIUS_MD))
                    .bg(UiColors::tint(color, 0.10))
                    .border_1()
                    .border_color(UiColors::tint(color, 0.22))
                    .text_size(px(theme::TEXT_SM))
                    .child(
                        div()
                            .flex_none()
                            .pt(px(1.))
                            .child(icon(IconName::Merge, color).size(px(14.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_color(ui.foreground)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(text),
                            )
                            .child(detail)
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .ml(px(-4.))
                                    .children(buttons),
                            ),
                    )
                    .into_any_element(),
            );
        }
        banners
    }

    fn render_row(
        &self,
        index: usize,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let selected = self.selected.as_ref() == Some(&row.key);
        let state = self.row_state(row, cx);
        let checkable = self.row_checkable(row);
        let (icon_element, name, name_color, detail, strike) = match &row.kind {
            RowKind::Repo { name, branch } => (
                icon(IconName::Branch, ui.violet)
                    .size(px(14.))
                    .into_any_element(),
                name.clone(),
                ui.foreground,
                branch.clone(),
                false,
            ),
            // The count is a bare number: "Unversioned Files 2 files" doesn't fit the island in
            // Russian («Неотслеживаемые файлы 2 файла»).
            // An agent changelist: session's agent icon and title ("Gemini · Refactoring…").
            RowKind::Group(GroupKind::Claude(session)) => {
                let (agent_id, agent_name) = self
                    .claude_groups
                    .agent(*session)
                    .unwrap_or(("claude", "Claude"));
                let glyph = match crate::base::agent_registry::descriptor(agent_id, cx) {
                    Some(desc) => icons::agent_brand_icon(&desc, 13., ui).into_any_element(),
                    None => icon(IconName::Agents, ui.accent_text)
                        .size(px(13.))
                        .into_any_element(),
                };
                (
                    glyph,
                    format!(
                        "{agent_name} · {}",
                        self.claude_groups.title(*session).unwrap_or_default()
                    ),
                    ui.foreground,
                    Some(row.files.len().to_string()),
                    false,
                )
            }
            RowKind::Group(group) => (
                div().into_any_element(),
                group.label().to_string(),
                if *group == GroupKind::Conflicts {
                    ui.vcs_conflict
                } else {
                    ui.foreground
                },
                Some(row.files.len().to_string()),
                false,
            ),
            RowKind::Dir { label } => (
                folder_icon(row.expanded, &ui).render().into_any_element(),
                label.clone(),
                ui.foreground,
                None,
                false,
            ),
            RowKind::File { name, detail } => {
                let change = &self.changes[row.files[0]];
                (
                    file_icon(name, &ui).render().into_any_element(),
                    name.clone(),
                    git::status_color(change.status, &ui),
                    detail.clone(),
                    change.status == FileStatus::Deleted,
                )
            }
        };
        let group_row = matches!(row.kind, RowKind::Group(_) | RowKind::Repo { .. });
        // The conflicts group offers the Conflicts dialog right on its row.
        let resolve = matches!(row.kind, RowKind::Group(GroupKind::Conflicts)).then(|| {
            link(("commit-resolve", index), tr("Resolve"), ui.accent_text, ui)
                .flex_none()
                .on_click(|_, window, cx| {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(git::ResolveConflicts), cx)
                })
        });
        let key = row.key.clone();
        let id = row_id(&key);
        let (click, secondary, toggle) = (key.clone(), key.clone(), key.clone());
        let body = div()
            // An id: the hover backdrop fades.
            .id(("commit-row-body", id))
            .size_full()
            .flex()
            .items_center()
            .gap_1p5()
            .pl(px(ROW_PADDING + row.depth as f32 * INDENT))
            .pr_2()
            .rounded(px(RADIUS_SM))
            .when(!selected, |body| {
                body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
            })
            .child(chevron(
                row.expandable(),
                self.disclosure.chevron(&row.key, row.expanded, window),
                ui,
            ))
            .child(if checkable {
                ui::checkbox(("commit-check", id), state, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        window.focus(&this.focus_handle);
                        this.toggle_row(&toggle, cx);
                        cx.stop_propagation();
                    }))
                    .into_any_element()
            } else {
                // Conflicted files can't be checked: an empty column keeps the names aligned.
                div().flex_none().w(px(14.)).into_any_element()
            })
            .child(icon_element)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(name_color)
                    .when(group_row, |name| name.font_weight(FontWeight::MEDIUM))
                    .when(strike, |name| name.line_through())
                    .child(name),
            )
            .children(detail.map(|detail| {
                div()
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(detail)
            }))
            .children(resolve.map(|resolve| div().flex_1().flex().justify_end().child(resolve)));
        let body = selection(body, ("commit-row-selected", id), selected, focused, ui);
        let row = div()
            .id(index)
            .group(ROW_GROUP)
            .h(px(ROW_HEIGHT))
            .w_full()
            .px(px(ROW_INSET))
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(click.clone(), event.click_count(), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(Some(secondary.clone()), event.position, window, cx)
                }),
            )
            .child(body);
        let arrived = self
            .arrivals
            .get(&key)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        let unfold = self.disclosure.unfold(index, window).min(arrived);
        unfold_style(row, unfold).into_any_element()
    }

    /// No changes, no repository, or still looking for repositories: it fades in (each of them).
    fn render_empty(&self, cx: &App) -> AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let (id, glyph, title, hint) = if git.is_discovering() {
            (
                0usize,
                IconName::Refresh,
                tr("Looking for repositories…"),
                None,
            )
        } else if git.repos().is_empty() {
            (
                1,
                IconName::Branch,
                tr("No Git repository"),
                Some(SharedString::from(trf(
                    "Open a folder with a repository: {0}",
                    &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                ))),
            )
        } else {
            (
                2,
                IconName::Check,
                tr("No changes"),
                Some(tr("Edits to the project's files show up here").into()),
            )
        };
        let empty = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .px_4()
            .child(icon(glyph, ui.dim).size(px(20.)))
            .child(div().text_color(ui.text_muted).child(title))
            .children(hint.map(|hint| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .text_center()
                    .child(hint)
            }));
        Appear::fade().apply(("commit-empty", id), empty)
    }

    /// The message field: its focus ring comes and goes (`ui::focus_field`); a message put into it
    /// fades in. The bottom-right carries the signed agent button ("Write with Gemini") or
    /// "Connect an agent…" when none is connected.
    fn render_message(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let focused = self.message.focus_handle(cx).is_focused(window);
        let generate = self.can_generate(cx);
        let no_agent = crate::base::agent_registry::default_enabled_factory(cx).is_none();
        let shown = self
            .message_replaced
            .map_or(1., |since| motion::animate(since, motion::FADE, window));
        let action_button = if generate {
            Some(self.render_generate_button(cx))
        } else if no_agent {
            Some(
                div()
                    .id("commit-connect-agent")
                    .h(px(22.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(ui.input_border)
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                    .child(icon(IconName::Agents, ui.text_muted).size(px(12.)))
                    .child(tr("Connect an agent…"))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, window, cx| {
                        cx.stop_propagation();
                        window.dispatch_action(Box::new(agents::OpenSettings), cx);
                    })
                    .into_any_element(),
            )
        } else {
            None
        };
        let field = div()
            .flex_none()
            .relative()
            .min_h(px(MESSAGE_HEIGHT))
            .mx_2()
            .flex()
            .flex_col()
            .rounded(px(RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(MESSAGE_HEIGHT - 28.))
                    .pl_1()
                    .pt_1()
                    .pr(px(ui::ICON_BUTTON_SIZE + 6.))
                    .child(
                        div()
                            .size_full()
                            .when(shown < 1., |text| text.opacity(shown))
                            .child(self.message.clone()),
                    )
                    .child(
                        div().absolute().top(px(3.)).right(px(3.)).child(
                            ui::icon_button("commit-history", IconName::History, ui)
                                .tooltip(ui::tooltip(tr("Commit Message History"), None))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.show_history(event.position, window, cx)
                                    }),
                                ),
                        ),
                    ),
            )
            .children(action_button.map(|btn| {
                div()
                    .px_1p5()
                    .pb_1p5()
                    .pt_0p5()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(btn)
            }));
        ui::focus_field(field, "commit-message-field", focused, ui)
    }

    /// Signed button in the message field: "Write with <Agent>"; while generating, it pulses and a
    /// click stops it.
    fn render_generate_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let generating = self.generating.is_some();
        let desc = self.claude.read(cx).factory().descriptor().clone();
        let brand = crate::base::icons::agent_brand_color(&desc, ui);
        let label = if generating {
            tr("Stop Generating").to_string()
        } else {
            trf("Write with {0}", &[&desc.name])
        };
        let button = div()
            .id("commit-generate")
            .h(px(22.))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(if generating {
                UiColors::tint(brand, 0.65)
            } else {
                UiColors::tint(brand, 0.35)
            })
            .bg(if generating {
                UiColors::tint(brand, 0.24)
            } else {
                UiColors::tint(brand, 0.12)
            })
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.foreground)
            .cursor_pointer()
            .hover(move |s| s.bg(UiColors::tint(brand, 0.22)))
            .child(crate::base::icons::agent_brand_icon(&desc, 12., ui))
            .child(label)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.generate_message(cx)
            }));
        let pulse = self
            .generating_since
            .filter(|_| generating && motion::enabled());
        let animation = if pulse.is_some() {
            Animation::new(GENERATING_PULSE).repeat()
        } else {
            Animation::new(Duration::from_nanos(1))
        };
        div()
            .child(button)
            .with_animation("commit-generating", animation, move |button, _| {
                let Some(since) = pulse else {
                    return button;
                };
                let phase =
                    (since.elapsed().as_secs_f32() / GENERATING_PULSE.as_secs_f32()).fract();
                button.opacity(0.45 + 0.55 * (0.5 + 0.5 * (TAU * phase).cos()))
            })
            .into_any_element()
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let merging = !self.merging_repos(cx).is_empty();
        // A merge whose result is HEAD's tree has no changes, and still needs its commit.
        let can_commit = !self.committing && (!self.changes.is_empty() || merging);
        let commit_keys = ui::shortcut_for(&CommitChanges, cx);
        let push_keys = ui::shortcut_for(&CommitAndPush, cx);
        div()
            .flex_none()
            .px_2()
            .pt_2()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("commit-amend")
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .hover(move |style| style.text_color(ui.foreground))
                            .when(merging, |amend| {
                                amend.opacity(0.5).tooltip(ui::tooltip(
                                    tr("A merge is in progress: commit it instead of amending"),
                                    None,
                                ))
                            })
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_amend(cx)),
                            )
                            .child(ui::checkbox(
                                "commit-amend-check",
                                if self.amend {
                                    CheckState::Checked
                                } else {
                                    CheckState::Unchecked
                                },
                                ui,
                            ))
                            .child(tr("Amend")),
                    )
                    .child(div().flex_1())
                    .children(self.committing.then(|| {
                        Appear::fade().apply(
                            "commit-committing",
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(tr("Committing…")),
                        )
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::primary_button("commit-button", tr("Commit"), can_commit, ui)
                            .tooltip(ui::tooltip(tr("Commit"), commit_keys))
                            .when(can_commit, |button| {
                                button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.commit(false, window, cx)
                                }))
                            }),
                    )
                    .child(
                        ui::available(
                            ui::text_button(
                                "commit-push-button",
                                tr("Commit and Push…"),
                                false,
                                ui,
                            ),
                            can_commit,
                        )
                        .tooltip(ui::tooltip(tr("Commit and Push…"), push_keys))
                        .when(can_commit, |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.commit(true, window, cx)
                            }))
                        }),
                    ),
            )
    }
}

impl Focusable for CommitPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CommitPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.read_unread_chats(cx);
        let ui = Theme::ui(cx);
        self.resizing &= cx.has_active_drag();
        let root = div()
            .key_context("CommitPanel")
            .relative()
            .flex_none()
            .w(px(self.width.get()))
            .h_full()
            .flex()
            .flex_col()
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .on_action(cx.listener(|this, _: &CommitChanges, window, cx| {
                if this.tab == CommitTab::Commit {
                    this.commit(false, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &CommitAndPush, window, cx| {
                if this.tab == CommitTab::Commit {
                    this.commit(true, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleAmend, _, cx| this.toggle_amend(cx)))
            .on_action(
                cx.listener(|this, _: &GenerateCommitMessage, _, cx| this.generate_message(cx)),
            )
            .on_action(cx.listener(|this, action: &UseMessage, _, cx| {
                if let Some(message) = this.history.get(action.0).cloned() {
                    this.set_message(&message, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowCommitTab, window, cx| {
                this.switch_tab(CommitTab::Commit, window, cx);
                this.focus_changes(window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &ShowStashTab, window, cx| this.show_stash(window, cx)),
            )
            // Esc in the message field, with nothing for the field to clear: back to the editor.
            .on_action(
                cx.listener(|_, _: &editor::Cancel, _, cx| cx.emit(CommitPanelEvent::FocusEditor)),
            )
            .on_drag_move(cx.listener(
                |this, event: &DragMoveEvent<ui::DraggedLeftIslandEdge>, _, cx| {
                    let width = f32::from(event.event.position.x - event.bounds.left())
                        - ui::resize_handle_center(ui::style(cx));
                    this.width.set(width);
                    this.resizing = true;
                    cx.notify();
                },
            ))
            .child(self.render_tabs(cx))
            .child(self.render_toolbar(window, cx));
        // The tab's content fades in when the tab is switched.
        if self
            .tab_switched
            .is_some_and(|since| !motion::running(since, motion::FADE))
        {
            self.tab_switched = None;
        }
        let shown = self
            .tab_switched
            .map_or(1., |since| motion::animate(since, motion::FADE, window));
        let content = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when(shown < 1., |content| content.opacity(shown));
        let content = match self.tab {
            CommitTab::Commit => self.render_commit_tab(content, window, cx),
            CommitTab::Stash => content.child(div().flex_1().min_h_0().child(self.stash.clone())),
        };
        let center = ui::resize_handle_center(ui::style(cx));
        root.child(content)
            .child(ui::left_island_resize_handle(
                "commit-resize",
                self.resizing,
                center,
                ui,
            ))
            .child(ContextMenu::slot(
                "commit-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

impl CommitPanel {
    /// The Commit tab: the banners of operations in progress, the changes, the message, Commit.
    fn render_commit_tab(&mut self, root: Div, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        // Arrivals that have unfolded are forgotten.
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let focused = self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window));
        let list = if self.rows.is_empty() {
            self.render_empty(cx)
        } else {
            uniform_list(
                "commit-rows",
                self.rows.len(),
                cx.processor(move |this, range: Range<usize>, window, cx| {
                    range
                        .map(|index| this.render_row(index, focused, window, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.scroll.clone())
            .size_full()
            .into_any_element()
        };
        let hints = (focused && !self.rows.is_empty()).then(|| {
            div().flex_none().px_3().pb_1p5().child(
                ui::hint_bar(
                    &[("␣", tr("check")), ("↵", tr("diff")), ("F4", tr("open"))],
                    ui,
                )
                .gap_3(),
            )
        });
        let banners = self.render_banners(cx);
        root.children(banners)
            .child(
                div()
                    .key_context("CommitChanges")
                    .track_focus(&self.focus_handle)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                        this.move_selection(|current, _| current.map_or(0, |i| i + 1), cx)
                    }))
                    .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                        this.move_selection(
                            |current, _| current.map_or(0, |i| i.saturating_sub(1)),
                            cx,
                        )
                    }))
                    .on_action(
                        cx.listener(|this, _: &SelectFirst, _, cx| {
                            this.move_selection(|_, _| 0, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                        this.move_selection(|_, len| len - 1, cx)
                    }))
                    .on_action(cx.listener(Self::expand))
                    .on_action(cx.listener(Self::collapse))
                    .on_action(cx.listener(Self::toggle_checked))
                    .on_action(cx.listener(Self::show_diff))
                    .on_action(cx.listener(Self::jump_to_source))
                    .on_action(cx.listener(Self::rollback))
                    .on_action(cx.listener(Self::show_diff_with_head))
                    .on_action(cx.listener(Self::move_to_changes))
                    .on_action(cx.listener(Self::delete))
                    .on_action(cx.listener(Self::copy_path))
                    .on_action(cx.listener(Self::add_to_gitignore))
                    .on_action(cx.listener(Self::merge_file))
                    .on_action(cx.listener(|this, _: &AcceptYours, _, cx| {
                        this.accept(ConflictSide::Ours, cx)
                    }))
                    .on_action(cx.listener(|this, _: &AcceptTheirs, _, cx| {
                        this.accept(ConflictSide::Theirs, cx)
                    }))
                    .on_action(cx.listener(Self::stash_selected))
                    .on_action(
                        cx.listener(|this, _: &ExpandAll, _, cx| this.set_all_expanded(true, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &CollapseAll, _, cx| {
                            this.set_all_expanded(false, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &ToggleGroupByDirectory, _, cx| {
                        this.group_by_directory = !this.group_by_directory;
                        this.rebuild(cx);
                    }))
                    .on_action(cx.listener(|this, _: &Refresh, _, cx| {
                        this.git.update(cx, |git, cx| git.refresh(cx))
                    }))
                    .on_action(cx.listener(Self::show_context_menu))
                    .on_action(cx.listener(|this, _: &FocusMessage, window, cx| {
                        this.focus_message(window, cx)
                    }))
                    .on_action(
                        cx.listener(|_, _: &Cancel, _, cx| cx.emit(CommitPanelEvent::FocusEditor)),
                    )
                    .child(
                        div()
                            .id("commit-list")
                            .flex_1()
                            .min_h_0()
                            .pt_0p5()
                            .pb_2()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                    this.secondary_click(None, event.position, window, cx)
                                }),
                            )
                            .child(list),
                    )
                    .children(hints),
            )
            .child(ui::divider(ui).mx(px(ui::GAP)))
            .child(div().h_2())
            .child(self.render_message(window, cx))
            .child(self.render_footer(cx))
    }
}
