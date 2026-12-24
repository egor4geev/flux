use crate::api::{CommitAgentSource, CommitPanelEvent};
use crate::model::commit::panel::{AgentGroups, RowKind};
use crate::stash_panel::{StashPanel, StashPanelEvent};
use crate::ui::commit::panel::{CommitPanel, CommitTab};
use crate::ui::diff_pane::DiffTarget;
use crate::{Change, GitStore};
use flux_base::components::{self as ui};
use flux_base::i18n::tr;
use flux_base::motion::{self, Disclosure};
use flux_editor::Editor;
use gpui::prelude::*;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy,
    UniformListScrollHandle, Window,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

impl EventEmitter<CommitPanelEvent> for CommitPanel {}

impl CommitPanel {
    pub fn new(
        git: Entity<GitStore>,
        claude: Box<dyn CommitAgentSource>,
        width: ui::LeftIslandWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| Editor::message(tr("Commit Message"), window, cx));
        let stash = cx.new(|cx| StashPanel::new(git.clone(), window, cx));
        let this = cx.weak_entity();
        let subscriptions = vec![
            cx.observe(&git, |this, _, cx| this.changes_changed(cx)),
            // Not every event: a streaming answer notifies the store with each token.
            claude.subscribe(
                Box::new(move |cx| {
                    this.update(cx, |this, cx| this.claude_changed(cx)).ok();
                }),
                cx,
            ),
            // A message being written answers what was said under it.
            cx.subscribe(&message, |this, _, event: &flux_editor::EditorEvent, cx| {
                if *event == flux_editor::EditorEvent::Edited && this.problem.take().is_some() {
                    cx.notify();
                }
            }),
            // The stash tab's toolbar follows its selection.
            cx.observe(&stash, |_, _, cx| cx.notify()),
            cx.subscribe(&stash, |_, _, event: &StashPanelEvent, cx| match event {
                StashPanelEvent::FocusEditor => cx.emit(CommitPanelEvent::FocusEditor),
            }),
        ];
        let mut panel = Self {
            git,
            tab: CommitTab::Commit,
            tab_switched: None,
            stash,
            message,
            message_replaced: None,
            merge_message: None,
            amend: false,
            amend_message: None,
            template_offered: None,
            group_by_directory: false,
            collapsed: HashSet::new(),
            disclosure: Disclosure::default(),
            changes: Vec::new(),
            rows: Vec::new(),
            arrivals: HashMap::new(),
            rows_settled: false,
            selected: None,
            problem: None,
            stashes: 0,
            committing: false,
            focus_handle: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            width,
            resizing: false,
            in_window: false,
            menu: None,
            history: Vec::new(),
            claude,
            claude_lists: Vec::new(),
            chat_read: None,
            claude_groups: AgentGroups::default(),
            claude_checked: HashSet::new(),
            generating: None,
            generating_since: None,
            generating_stop: None,
            _subscriptions: subscriptions,
        };
        panel.claude_lists = panel.read_claude_lists(cx);
        panel.claude_groups = AgentGroups::build(&panel.claude_lists);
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
    pub(in crate::ui::commit::panel) fn switch_tab(
        &mut self,
        tab: CommitTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab == tab {
            return;
        }
        let focused = self.contains_focus(window, cx);
        self.set_tab(tab, cx);
        if focused {
            self.focus_changes(window, cx);
        }
    }

    pub(in crate::ui::commit::panel) fn set_tab(&mut self, tab: CommitTab, cx: &mut Context<Self>) {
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

    /// The "Changes" window took the panel (or gave it back): it fills the place it is given, and starts at a file.
    pub(crate) fn set_in_window(&mut self, in_window: bool, cx: &mut Context<Self>) {
        self.in_window = in_window;
        if in_window && self.selected_file().is_none() {
            let first = self
                .rows
                .iter()
                .position(|row| matches!(row.kind, RowKind::File { .. }));
            if let Some(first) = first {
                self.select_row(first, ScrollStrategy::Top, cx);
            }
        }
        cx.notify();
    }

    /// The panel is in the "Changes" window: the island keeps its place empty.
    pub fn in_window(&self) -> bool {
        self.in_window
    }

    /// The file chosen in the Commit tab; `true` — it is an agent's, shown against its text before the agent.
    pub(crate) fn chosen_change(&self) -> Option<(Change, bool)> {
        if self.tab != CommitTab::Commit {
            return None;
        }
        let change = self.selected_file()?.clone();
        let before_agent = self.claude_file(&change).is_some();
        Some((change, before_agent))
    }

    /// In the Stash tab, the chosen file of the selected stash; `None` — the other tab is shown.
    pub(crate) fn stash_target(&self, cx: &App) -> Option<Option<DiffTarget>> {
        (self.tab == CommitTab::Stash).then(|| self.stash.read(cx).target(cx))
    }

    /// The text of an agent's file before it (`Some(None)` — the agent created it).
    pub(crate) fn text_before_agent(&self, change: &Change, cx: &App) -> Option<Option<Arc<str>>> {
        self.claude_original(change, cx)
    }

    pub(crate) fn commit_checked(
        &mut self,
        push: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab == CommitTab::Commit {
            self.commit(push, window, cx)
        }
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
}

impl Focusable for CommitPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
