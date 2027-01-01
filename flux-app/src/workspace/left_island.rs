use gpui::{App, Context, Entity, Focusable, SharedString, Subscription, Window, prelude::*};
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::islands::BottomTool;
use super::structs::left_island::LeftIsland;
use super::structs::tree_panel::TreePanel;
use super::{LeftTool, RightTool, TabItem, Workspace};
use crate::agents;
use crate::base::components as ui;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::theme::Theme;
use crate::frame::launchpad::Tool;
use crate::i18n::trf;
use crate::plugins::ToolKey;
use crate::project::file_tree::{FileTreeEvent, FileTreePanel};
use crate::project::state;

impl LeftIsland {
    /// A new window: the tree.
    pub(super) fn new() -> Self {
        Self {
            tree: true,
            commit: false,
            tree_before_commit: false,
            console: false,
            before_console: (true, false),
            plugin: None,
            before_plugin: (true, false),
            pending_plugin: None,
        }
    }

    pub(super) fn tree_open(&self) -> bool {
        self.tree
    }

    pub(super) fn commit_open(&self) -> bool {
        self.commit
    }

    pub(super) fn console_open(&self) -> bool {
        self.console
    }

    /// The plugin's window shown on the left, if any.
    pub(super) fn plugin(&self) -> Option<ToolKey> {
        self.plugin
    }

    /// What is shown: the console over a plugin's window over the commit window over the tree.
    pub(super) fn tool(&self, has_tree: bool, has_commit: bool) -> Option<LeftTool> {
        if self.console {
            Some(LeftTool::Console)
        } else if let Some(key) = self.plugin {
            Some(LeftTool::Plugin(key))
        } else if self.commit && has_commit {
            Some(LeftTool::Commit)
        } else {
            (self.tree && has_tree).then_some(LeftTool::Tree)
        }
    }

    /// The tree is shown or hidden; what is over it stays.
    pub(super) fn set_tree(&mut self, open: bool) {
        self.tree = open;
    }

    /// Something over the tree's place: the commit window, the console, a plugin's window.
    pub(super) fn tree_covered(&self) -> bool {
        self.commit || self.console || self.plugin.is_some()
    }

    /// The commit window, the console and a plugin's window go; the tree is as it was.
    pub(super) fn uncover_tree(&mut self) {
        self.commit = false;
        self.console = false;
        self.plugin = None;
    }

    /// The island goes with whatever it shows; nothing comes back in its place.
    pub(super) fn close(&mut self) {
        self.uncover_tree();
        self.tree = false;
        self.pending_plugin = None;
        self.forget_tree_before_commit();
        self.forget_before_console();
        self.forget_before_plugin();
    }

    /// The tree alone: whatever was over it goes.
    pub(super) fn show_tree(&mut self) {
        self.uncover_tree();
        self.tree = true;
    }

    /// Another project in the window: what belonged to the old one goes (the tree comes with the
    /// new root).
    pub(super) fn forget_project(&mut self) {
        self.uncover_tree();
        self.pending_plugin = None;
    }

    /// The commit window in place of the tree; the console and a plugin's window give it back
    /// the tree they replaced first, so that hiding the commit window brings it.
    pub(super) fn show_commit(&mut self, has_tree: bool) {
        if self.console {
            self.console = false;
            self.tree = self.before_console.0;
        }
        if self.plugin.take().is_some() {
            self.tree = self.before_plugin.0 && has_tree;
        }
        if !self.commit {
            self.tree_before_commit = self.tree;
            self.tree = false;
            self.commit = true;
        }
    }

    /// The commit window goes; the tree comes back if it was there.
    pub(super) fn hide_commit(&mut self) {
        self.commit = false;
        self.tree = self.tree_before_commit;
    }

    /// Hiding the commit window leaves the island empty (its launchpad icon).
    pub(super) fn forget_tree_before_commit(&mut self) {
        self.tree_before_commit = false;
    }

    /// The console in place of whatever is shown. `true` — it was not shown before.
    pub(super) fn show_console(&mut self) -> bool {
        if self.console {
            return false;
        }
        self.before_console = (self.tree, self.commit);
        self.tree = false;
        self.commit = false;
        self.plugin = None;
        self.console = true;
        true
    }

    /// The console goes; the tree or the commit window it replaced comes back, if it exists.
    pub(super) fn hide_console(&mut self, has_tree: bool, has_commit: bool) {
        self.console = false;
        let (tree, commit) = self.before_console;
        self.tree = tree && has_tree;
        self.commit = commit && has_commit;
    }

    /// Hiding the console leaves the island empty (its launchpad icon).
    pub(super) fn forget_before_console(&mut self) {
        self.before_console = (false, false);
    }

    /// A plugin's window in place of whatever is shown; the console over it goes first.
    pub(super) fn show_plugin(&mut self, key: ToolKey, has_tree: bool, has_commit: bool) {
        self.pending_plugin = None;
        if self.console {
            self.hide_console(has_tree, has_commit);
        }
        if self.plugin.is_none() {
            self.before_plugin = (self.tree, self.commit);
        }
        self.tree = false;
        self.commit = false;
        self.plugin = Some(key);
    }

    /// The plugin's window goes; the tree or the commit window it replaced comes back, if it
    /// exists.
    pub(super) fn hide_plugin(&mut self, has_tree: bool, has_commit: bool) {
        self.plugin = None;
        let (tree, commit) = self.before_plugin;
        self.tree = tree && has_tree;
        self.commit = commit && has_commit;
    }

    /// Hiding the plugin's window leaves the island empty (its icon, not a restoring hide).
    pub(super) fn forget_before_plugin(&mut self) {
        self.before_plugin = (false, false);
    }

    /// The plugin's window the saved state had on the left, once: the plugins are found.
    pub(super) fn take_pending_plugin(&mut self) -> Option<(SharedString, SharedString)> {
        self.pending_plugin.take()
    }

    /// The saved state had the commit window (the tree under it).
    pub(super) fn restore_commit(&mut self) {
        self.tree_before_commit = true;
        self.tree = false;
        self.commit = true;
    }

    /// The saved state had the console.
    pub(super) fn restore_console(&mut self) {
        self.before_console = (self.tree, false);
        self.tree = false;
        self.console = true;
    }

    /// The saved state had a plugin's window: the island waits empty until the plugins are found.
    pub(super) fn restore_plugin(&mut self, saved: Option<(SharedString, SharedString)>) {
        if let Some(saved) = saved {
            self.pending_plugin = Some(saved);
        }
        self.tree = false;
    }

    /// How the project's state saves the island; `plugin_saved` — the plugin's window is known to
    /// its plugin's manifest and goes with the state.
    pub(super) fn saved(&self, plugin_saved: bool) -> state::LeftIsland {
        if self.console {
            state::LeftIsland::Claude
        } else if plugin_saved {
            state::LeftIsland::Plugin
        } else if self.commit {
            state::LeftIsland::Commit
        } else if self.tree {
            state::LeftIsland::Tree
        } else {
            state::LeftIsland::Hidden
        }
    }
}

impl Workspace {
    // --- File tree ---

    pub(super) fn build_tree(
        root: PathBuf,
        width: ui::LeftIslandWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TreePanel {
        let panel = cx.new(|cx| FileTreePanel::new(root, width, window, cx));
        let subscription = cx.subscribe_in(&panel, window, Self::on_tree_event);
        TreePanel {
            panel,
            _subscription: subscription,
        }
    }

    fn on_tree_event(
        &mut self,
        _: &Entity<FileTreePanel>,
        event: &FileTreeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FileTreeEvent::Open { path, focus } => self.open_file(path.clone(), *focus, window, cx),
            FileTreeEvent::FocusEditor => self.focus_active(window, cx),
            FileTreeEvent::Moved { from, to } => self.documents_moved(from, to, cx),
            FileTreeEvent::Removed { paths } => self.files_deleted(paths, window, cx),
            FileTreeEvent::Error { title, body } => {
                let notification = Notification::error(title.clone())
                    .body(body.clone())
                    .group(NotificationGroup::Files);
                self.notify(notification, cx)
            }
            FileTreeEvent::DiskChanged(paths) => {
                // A config file or a `package.json` may start or stop language servers.
                self.lsp
                    .update(cx, |store, cx| store.disk_changed(paths.as_deref(), cx));
                if crate::run::changes_configs(paths.as_deref()) {
                    self.reload_run_configs(cx);
                    self.run.marks.update(cx, |marks, cx| marks.look_again(cx));
                }
                self.debugger_files_changed(paths.as_deref(), cx);
                self.sync_documents(paths.clone(), cx)
            }
        }
    }

    /// Whether a launchpad tool window is open: its button is highlighted.
    pub(crate) fn tool_open(&self, tool: Tool, cx: &App) -> bool {
        match tool {
            Tool::Project => !self.covered() && self.left.tree_open() && self.file_tree.is_some(),
            Tool::Commit => !self.covered() && self.left.commit_open(),
            Tool::FindInFiles => self.project_search.read(cx).is_open(),
            Tool::Terminal => !self.covered() && self.bottom_tool() == Some(BottomTool::Terminal),
            Tool::Git => !self.covered() && self.bottom_tool() == Some(BottomTool::Git),
            Tool::Problems => self.problems_shown(),
            Tool::Run => self.run_panel_shown(),
            Tool::Debug => self.debug_panel_shown(),
            Tool::Agents => !self.covered() && self.left.console_open(),
            Tool::Boards => self.library.open() && !self.home.open,
            Tool::Flows => self.flows_open && !self.home.open,
            Tool::Notifications => self.journal_open,
            Tool::Settings => crate::frame::settings_view::is_open(self),
        }
    }

    /// A count on a launchpad tool: the number of changes on Commit, of errors on Problems, unread
    /// notifications, or pending automation approvals.
    pub(crate) fn tool_badge(&self, tool: Tool, cx: &App) -> Option<usize> {
        match tool {
            Tool::Commit => Some(self.git.read(cx).change_count()).filter(|count| *count > 0),
            Tool::Problems => Some(self.problems.read(cx).counts().0).filter(|errors| *errors > 0),
            Tool::Flows => {
                Some(crate::flows::service::pending_approvals_count(cx)).filter(|count| *count > 0)
            }
            Tool::Notifications => {
                Some(self.notification_center.read(cx).unread_count()).filter(|count| *count > 0)
            }
            _ => None,
        }
    }

    /// A dot on a launchpad tool instead of a count: Claude working (the accent) or waiting for
    /// the user (the warning color), or Automations active / paused / stopped.
    pub(crate) fn tool_dot(&self, tool: Tool, cx: &App) -> Option<gpui::Hsla> {
        let ui = Theme::ui(cx);
        match tool {
            Tool::Agents => match self.claude.read(cx).activity(cx) {
                agents::Activity::Working => Some(ui.accent),
                agents::Activity::Waiting => Some(ui.warning),
                _ => None,
            },
            Tool::Flows => {
                if crate::flows::service::is_kill_switch_active(cx) {
                    Some(ui.error)
                } else if crate::flows::service::active_runs_count(cx) > 0 {
                    Some(ui.accent)
                } else if crate::flows::service::has_paused_queue(cx) {
                    Some(ui.warning)
                } else {
                    None
                }
            }
            Tool::Debug => (self.debug.debugger.read(cx).session())
                .filter(|session| session.looks_standing())
                .map(|_| ui.warning),
            _ => None,
        }
    }

    /// Whether a launchpad tool is there: Claude only while it is on in the settings, the debugger
    /// while there is something of it to look at.
    pub(crate) fn tool_visible(&self, tool: Tool, cx: &App) -> bool {
        match tool {
            Tool::Agents => agents::enabled(cx),
            Tool::Debug => self.debug.open || self.debug.debugger.read(cx).session().is_some(),
            _ => true,
        }
    }

    /// The badge of a tool is an alarm (the error color): unread error notifications or pending
    /// automation approvals / active kill switch.
    pub(crate) fn tool_badge_alarm(&self, tool: Tool, cx: &App) -> bool {
        match tool {
            Tool::Notifications => {
                self.notification_center.read(cx).unread_kind()
                    == Some(crate::base::notifications::NotificationKind::Error)
            }
            Tool::Flows => {
                crate::flows::service::is_kill_switch_active(cx)
                    || crate::flows::service::pending_approvals_count(cx) > 0
            }
            _ => false,
        }
    }

    /// What goes on in Automations shows on their button.
    pub(super) fn watch_flows(cx: &mut Context<Self>) -> Option<Subscription> {
        let flows = crate::flows::service::global(cx)?;
        Some(cx.observe(&flows, |_, _, cx| cx.notify()))
    }

    /// Toggles the full-content Automations workspace mode (⇧⌘2).
    pub(crate) fn toggle_flows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.flows_open && !self.home.open {
            self.leave_flows(window, cx);
        } else {
            self.open_flows(window, cx);
        }
    }

    /// Opens the full-content Automations view without toggling it closed if already open.
    pub(crate) fn open_flows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_library(window, cx);
        self.leave_home(window, cx);
        let root = self.root.clone();
        let view = self
            .flows_view
            .get_or_insert_with(|| cx.new(|cx| crate::flows::view::FlowsView::new(root, cx)))
            .clone();
        if !self.flows_open {
            self.begin_flows_transition(true);
        }
        self.sync_covered(cx);
        view.read(cx).focus(window);
        cx.notify();
    }

    /// What covers the islands and the editor goes — the start page, Automations: any other tool,
    /// a tab, a file brought forward takes it away first. `true` — something covered them.
    pub(crate) fn uncover(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let home = self.leave_home(window, cx);
        let library = self.close_library(window, cx);
        self.leave_flows(window, cx) || home || library
    }

    /// The start page or Automations are over the islands and the editor.
    pub(super) fn covered(&self) -> bool {
        self.flows_open || self.home.open || self.library.open()
    }

    /// Automations are what the user looks at: open, with no window over them.
    pub(super) fn flows_in_front(&self) -> bool {
        self.flows_open && !self.home.open && self.modal.is_none()
    }

    /// Automations go and the islands and the editor come back. The keyboard, if it was in them,
    /// goes to the editor. `true` — they were open.
    fn leave_flows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.flows_open {
            return false;
        }
        let focused = self
            .flows_view
            .as_ref()
            .is_some_and(|view| view.read(cx).contains_focus(window, cx));
        self.begin_flows_transition(false);
        self.sync_covered(cx);
        if focused {
            self.focus_active(window, cx);
        }
        cx.notify();
        true
    }

    fn begin_flows_transition(&mut self, open: bool) {
        let visibility = self.flows_visibility();
        self.flows_open = open;
        self.flows_transition =
            crate::base::motion::enabled().then(|| (Instant::now(), visibility));
    }

    pub(super) fn flows_visibility(&self) -> f32 {
        let target = if self.flows_open { 1. } else { 0. };
        self.flows_transition.map_or(target, |(since, from)| {
            crate::base::motion::lerp(
                from,
                target,
                crate::base::motion::progress(since, crate::base::motion::FADE),
            )
        })
    }

    /// What Automations and the start page cover is out of sight while they are open, and back in
    /// sight after: the plugins hear it (FluxGram notifies about a chat whose tab is behind them),
    /// and the journal on the right lets the cards show in the corner. The left island's window
    /// follows as the window draws ([`Self::sync_left_in_sight`]).
    pub(super) fn sync_covered(&mut self, cx: &mut Context<Self>) {
        self.sync_tabs_in_sight(cx);
        let in_sight = !self.covered();
        // The journal floats over them too: it stays in sight.
        match self.right_tool {
            Some(RightTool::Plugin(key)) => {
                if let Some(view) = self.plugin_tool_view(key, cx) {
                    view.update(cx, |view, cx| view.set_visible(in_sight, cx));
                }
                self.plugins
                    .update(cx, |store, _| store.tool_window_visibility(key, in_sight));
            }
            None => {}
        }
    }

    /// A plugin's tab is drawn only while it is the active one and nothing covers the
    /// editor: its elements' places (a picker under one) count then. A tab of a window with tabs
    /// is in sight then too (API 0.5).
    pub(super) fn sync_tabs_in_sight(&mut self, cx: &mut Context<Self>) {
        let mut in_sight = Vec::new();
        for tab in &self.tabs {
            if let TabItem::Plugin(key, view) = &tab.item {
                let shown = !self.covered() && self.areas.in_view(tab.area, tab.item.entity_id());
                if view.read(cx).is_visible() != shown {
                    view.update(cx, |view, cx| view.set_visible(shown, cx));
                }
                in_sight.push((*key, shown));
            }
        }
        if !in_sight.is_empty() {
            self.plugins
                .update(cx, |store, _| store.tabs_in_sight(&in_sight));
        }
    }

    /// Scenario helper: returns the window's Automations view entity (creating it if needed).
    #[cfg(feature = "scenario")]
    pub(crate) fn flows_view_entity(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Entity<crate::flows::view::FlowsView> {
        let root = self.root.clone();
        self.flows_view
            .get_or_insert_with(|| cx.new(|cx| crate::flows::view::FlowsView::new(root, cx)))
            .clone()
    }

    /// Opens a flow run's agent session in an editor chat tab ("Chat ↗" in Pulse).
    pub(crate) fn open_flow_session_tab(
        &mut self,
        session: Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.uncover(window, cx);
        if let Some(chat) = self.claude_chat(&session, cx)
            && let Some(index) = self
                .tabs
                .iter()
                .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.activate(index, window, cx);
            return;
        }
        let chat = self.new_claude_chat(&session, window, cx);
        let subscriptions = vec![cx.observe(&chat, |_, _, cx| cx.notify())];
        self.insert_tab(TabItem::Agent(chat), subscriptions, None, window, cx);
        cx.notify();
    }

    /// A plugin's window in the island on the left (API 0.5), in place of the tree or the
    /// commit window — and of the console, which goes; `focus` — with the keyboard (a restored one
    /// leaves it in the editor).
    pub(super) fn show_left_plugin(
        &mut self,
        key: ToolKey,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.plugin_tool_view(key, cx) else {
            return;
        };
        // Brought forward with the keyboard (its icon, the plugin's own `show`): Automations go.
        if focus {
            self.uncover(window, cx);
        }
        self.left
            .show_plugin(key, self.file_tree.is_some(), self.commit_panel.is_some());
        if focus {
            window.focus(&view.focus_handle(cx));
        }
        cx.notify();
    }

    /// The plugin's window of the left island goes; the tree or the commit window it replaced
    /// comes back, and the keyboard, if it was there, goes to the editor.
    pub(super) fn hide_left_plugin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.left.plugin().is_none() {
            return;
        }
        let focused = self.left_plugin_focused(window, cx);
        self.left
            .hide_plugin(self.file_tree.is_some(), self.commit_panel.is_some());
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        self.revealed = None;
        self.reveal_active(cx);
        cx.notify();
    }

    /// The title bar's button: the island goes, or the window it last showed comes back.
    pub(super) fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Behind Automations: the island comes into sight as it was.
        if self.uncover(window, cx) && self.left_tool().is_some() {
            return;
        }
        if self.left_tool().is_some() {
            self.left.close();
            self.focus_active(window, cx);
            return cx.notify();
        }
        match self.last_left {
            Some(LeftTool::Console) if agents::enabled(cx) => self.show_console(window, cx),
            Some(LeftTool::Commit) => self.show_commit_window(false, window, cx),
            Some(LeftTool::Plugin(key)) if self.plugin_tool_view(key, cx).is_some() => {
                self.show_left_plugin(key, true, window, cx)
            }
            _ => {
                self.left.show_tree();
                self.revealed = None;
                self.reveal_active(cx);
                cx.notify();
            }
        }
    }

    /// The keyboard is in the plugin's window of the left island.
    fn left_plugin_focused(&self, window: &Window, cx: &App) -> bool {
        self.left
            .plugin()
            .and_then(|key| self.plugin_tool_view(key, cx))
            .is_some_and(|view| view.read(cx).contains_focus(window, cx))
    }

    /// The plugin of the left island's window hears when it comes into sight and when it goes
    /// (its icon, the console over it, the tree in its place, Automations over the islands):
    /// checked as the window draws.
    pub(super) fn sync_left_in_sight(&mut self, cx: &mut Context<Self>) {
        let shown = match self.left_tool() {
            Some(LeftTool::Plugin(key)) if !self.covered() => Some(key),
            _ => None,
        };
        if shown == self.left_in_sight {
            return;
        }
        for (key, visible) in [(self.left_in_sight, false), (shown, true)] {
            let Some(key) = key else {
                continue;
            };
            if let Some(view) = self.plugin_tool_view(key, cx) {
                view.update(cx, |view, cx| view.set_visible(visible, cx));
            }
            self.plugins
                .update(cx, |store, _| store.tool_window_visibility(key, visible));
        }
        self.left_in_sight = shown;
    }

    pub(super) fn tree_panel(&self) -> Option<Entity<FileTreePanel>> {
        self.file_tree.as_ref().map(|tree| tree.panel.clone())
    }

    /// What the left island shows: the console over a plugin's window over the commit window over
    /// the tree.
    pub(super) fn left_tool(&self) -> Option<LeftTool> {
        self.left
            .tool(self.file_tree.is_some(), self.commit_panel.is_some())
    }

    /// The tree follows the active tab: its file is revealed and selected. Called when the tab
    /// changes and on any editor change; the tree is touched only when the file has changed.
    pub(super) fn reveal_active(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.tree_panel().filter(|_| self.left.tree_open()) else {
            return;
        };
        let path = self
            .active_editor()
            .and_then(|editor| editor.read(cx).document().path().map(Path::to_path_buf));
        if path == self.revealed {
            return;
        }
        if let Some(path) = &path {
            panel.update(cx, |panel, cx| panel.reveal(path, cx));
        }
        self.revealed = path;
    }

    /// cmd-1: show or hide the file tree.
    pub(super) fn toggle_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.tree_panel() else {
            return self.show_message(
                trf(
                    "No project folder — open one with {0}",
                    &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                )
                .into(),
                cx,
            );
        };
        // Behind Automations: the tree comes into sight as it was, not hidden by the toggle.
        if self.uncover(window, cx) && self.left_tool() == Some(LeftTool::Tree) {
            return;
        }
        let focused = panel.focus_handle(cx).contains_focused(window, cx);
        // The commit window gives its place back to the tree, and its focus with it: a hidden panel
        // that keeps focus would take the keys away — gpui finds no path from it to the window, and
        // ⌘0, ⌘K and the rest go nowhere.
        if self.left.tree_covered() {
            let commit_focused = self
                .commit_panel
                .as_ref()
                .is_some_and(|handle| handle.panel.read(cx).contains_focus(window, cx))
                || self.claude_console.read(cx).contains_focus(window, cx)
                || self.left_plugin_focused(window, cx);
            self.left.show_tree();
            if commit_focused {
                window.focus(&panel.focus_handle(cx));
            }
            self.revealed = None;
            self.reveal_active(cx);
            return cx.notify();
        }
        self.left.set_tree(!self.left.tree_open());
        if !self.left.tree_open() && focused {
            self.focus_active(window, cx);
        }
        self.revealed = None;
        self.reveal_active(cx);
        cx.notify();
    }

    /// cmd-shift-e: move focus to the file tree (showing it first); from the tree, back to the
    /// editor.
    pub(super) fn toggle_tree_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.tree_panel() else {
            return self.show_message(
                trf(
                    "No project folder — open one with {0}",
                    &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                )
                .into(),
                cx,
            );
        };
        self.uncover(window, cx);
        let handle = panel.focus_handle(cx);
        if self.left.tree_open() && handle.contains_focused(window, cx) {
            return self.focus_active(window, cx);
        }
        self.left.uncover_tree();
        if !self.left.tree_open() {
            self.left.set_tree(true);
            self.revealed = None;
            self.reveal_active(cx);
        }
        window.focus(&handle);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_shows_the_tree() {
        let left = LeftIsland::new();
        assert_eq!(left.tool(true, false), Some(LeftTool::Tree));
        assert_eq!(left.tool(false, false), None);
        assert_eq!(left.saved(false), state::LeftIsland::Tree);
    }

    #[test]
    fn the_console_gives_back_what_it_covered() {
        let mut left = LeftIsland::new();
        left.show_commit(true);
        assert_eq!(left.tool(true, true), Some(LeftTool::Commit));
        assert!(left.show_console());
        assert!(!left.show_console());
        assert_eq!(left.tool(true, true), Some(LeftTool::Console));
        assert_eq!(left.saved(false), state::LeftIsland::Claude);
        left.hide_console(true, true);
        assert_eq!(left.tool(true, true), Some(LeftTool::Commit));
        // The commit window gone meanwhile: nothing comes back in its place.
        left.show_console();
        left.hide_console(true, false);
        assert!(!left.commit_open());
        assert!(!left.tree_open());
    }

    #[test]
    fn the_commit_window_brings_the_tree_back_only_if_it_was_there() {
        let mut left = LeftIsland::new();
        left.show_commit(true);
        left.hide_commit();
        assert_eq!(left.tool(true, true), Some(LeftTool::Tree));
        left.show_commit(true);
        left.forget_tree_before_commit();
        left.hide_commit();
        assert_eq!(left.tool(true, true), None);
        assert_eq!(left.saved(false), state::LeftIsland::Hidden);
    }

    #[test]
    fn a_plugin_window_goes_under_the_console_and_back() {
        let key = ToolKey(7);
        let mut left = LeftIsland::new();
        left.show_plugin(key, true, false);
        assert_eq!(left.tool(true, false), Some(LeftTool::Plugin(key)));
        assert_eq!(left.saved(true), state::LeftIsland::Plugin);
        // Unknown to its plugin's manifest: saved as whatever is under it.
        assert_eq!(left.saved(false), state::LeftIsland::Hidden);
        // The console over the plugin's window: it takes its place; hiding it, the tree is under.
        left.show_console();
        assert_eq!(left.plugin(), None);
        left.hide_console(true, false);
        assert_eq!(left.tool(true, false), None);
        // Over the tree and hidden: the tree comes back; forgotten, nothing does.
        let mut left = LeftIsland::new();
        left.show_plugin(key, true, false);
        left.hide_plugin(true, false);
        assert_eq!(left.tool(true, false), Some(LeftTool::Tree));
        left.show_plugin(key, true, false);
        left.forget_before_plugin();
        left.hide_plugin(true, false);
        assert_eq!(left.tool(true, false), None);
    }

    #[test]
    fn the_commit_window_over_a_plugin_window_remembers_the_tree() {
        let key = ToolKey(3);
        let mut left = LeftIsland::new();
        left.show_plugin(key, true, false);
        left.show_commit(true);
        assert_eq!(left.plugin(), None);
        assert_eq!(left.tool(true, true), Some(LeftTool::Commit));
        left.hide_commit();
        assert_eq!(left.tool(true, true), Some(LeftTool::Tree));
    }

    #[test]
    fn the_saved_island_comes_back() {
        let mut left = LeftIsland::new();
        left.restore_commit();
        assert_eq!(left.tool(true, true), Some(LeftTool::Commit));
        left.hide_commit();
        assert!(left.tree_open());

        let mut left = LeftIsland::new();
        left.restore_console();
        assert_eq!(left.saved(false), state::LeftIsland::Claude);
        left.hide_console(true, false);
        assert!(left.tree_open());

        let mut left = LeftIsland::new();
        left.restore_plugin(Some(("todo".into(), "board".into())));
        assert_eq!(left.tool(true, false), None);
        assert_eq!(
            left.take_pending_plugin(),
            Some(("todo".into(), "board".into()))
        );
        assert_eq!(left.take_pending_plugin(), None);
        // Showing a plugin's window, another project: the pending one is forgotten.
        left.restore_plugin(Some(("todo".into(), "board".into())));
        left.forget_project();
        assert_eq!(left.take_pending_plugin(), None);
    }

    #[test]
    fn the_closed_island_brings_nothing_back() {
        let mut left = LeftIsland::new();
        left.show_console();
        left.close();
        assert_eq!(left.tool(true, true), None);
        left.show_console();
        left.hide_console(true, true);
        assert_eq!(left.tool(true, true), None);
    }

    #[test]
    fn the_tree_alone_uncovers_it() {
        let mut left = LeftIsland::new();
        left.show_console();
        assert!(left.tree_covered());
        left.show_tree();
        assert!(!left.tree_covered());
        assert_eq!(left.tool(true, true), Some(LeftTool::Tree));
    }
}
