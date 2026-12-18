use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui::{App, Context, Entity, Focusable, Subscription, Window, prelude::*};

use super::{LeftTool, RightTool, TabItem, Workspace};
use crate::claude;
use crate::file_tree::{FileTreeEvent, FileTreePanel};
use crate::i18n::trf;
use crate::launchpad::Tool;
use crate::notification_center::NotificationGroup;
use crate::notifications::Notification;
use crate::plugins::ToolKey;
use crate::theme::Theme;
use crate::ui;

/// The file tree and the subscription to its events; recreated whenever the project root changes.
pub(super) struct TreePanel {
    pub(super) panel: Entity<FileTreePanel>,
    _subscription: Subscription,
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
            FileTreeEvent::Removed { paths } => self.documents_removed(paths, window, cx),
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
                self.sync_documents(paths.clone(), cx)
            }
        }
    }

    /// Whether a launchpad tool window is open: its button is highlighted.
    pub(crate) fn tool_open(&self, tool: Tool, cx: &App) -> bool {
        match tool {
            Tool::Project => !self.flows_open && self.tree_open && self.file_tree.is_some(),
            Tool::Commit => !self.flows_open && self.commit_open,
            Tool::FindInFiles => self.project_search.read(cx).is_open(),
            Tool::Terminal => !self.flows_open && self.terminal_open && !self.git_open,
            Tool::Git => !self.flows_open && self.git_open,
            Tool::Claude => !self.flows_open && self.console_open,
            Tool::Flows => self.flows_open,
            Tool::Notifications => self.journal_open,
        }
    }

    /// A count on a launchpad tool: the number of changes on Commit, unread notifications, or
    /// pending automation approvals.
    pub(crate) fn tool_badge(&self, tool: Tool, cx: &App) -> Option<usize> {
        match tool {
            Tool::Commit => Some(self.git.read(cx).change_count()).filter(|count| *count > 0),
            Tool::Flows => {
                Some(crate::flow_service::pending_approvals_count(cx)).filter(|count| *count > 0)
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
            Tool::Claude => match self.claude.read(cx).activity(cx) {
                claude::Activity::Working => Some(ui.accent),
                claude::Activity::Waiting => Some(ui.warning),
                _ => None,
            },
            Tool::Flows => {
                if crate::flow_service::is_kill_switch_active(cx) {
                    Some(ui.error)
                } else if crate::flow_service::active_runs_count(cx) > 0 {
                    Some(ui.accent)
                } else if crate::flow_service::has_paused_queue(cx) {
                    Some(ui.warning)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Whether a launchpad tool is there: Claude only while it is on in the settings.
    pub(crate) fn tool_visible(&self, tool: Tool, cx: &App) -> bool {
        tool != Tool::Claude || claude::enabled(cx)
    }

    /// The badge of a tool is an alarm (the error color): unread error notifications or pending
    /// automation approvals / active kill switch.
    pub(crate) fn tool_badge_alarm(&self, tool: Tool, cx: &App) -> bool {
        match tool {
            Tool::Notifications => {
                self.notification_center.read(cx).unread_kind()
                    == Some(crate::notifications::NotificationKind::Error)
            }
            Tool::Flows => {
                crate::flow_service::is_kill_switch_active(cx)
                    || crate::flow_service::pending_approvals_count(cx) > 0
            }
            _ => false,
        }
    }

    /// Toggles the full-content Automations workspace mode (⇧⌘2).
    pub(crate) fn toggle_flows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.flows_open {
            self.leave_flows(window, cx);
        } else {
            self.open_flows(window, cx);
        }
    }

    /// Opens the full-content Automations view without toggling it closed if already open.
    pub(crate) fn open_flows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let view = self
            .flows_view
            .get_or_insert_with(|| cx.new(|cx| crate::flows_view::FlowsView::new(root, cx)))
            .clone();
        if !self.flows_open {
            self.begin_flows_transition(true);
        }
        self.sync_covered(cx);
        view.read(cx).focus(window);
        cx.notify();
    }

    /// Automations go and the islands and the editor come back: any other tool, a tab, a file
    /// brought forward leaves them first. The keyboard, if it was in them, goes to the editor.
    /// `true` — they were open.
    pub(crate) fn leave_flows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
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
        self.flows_transition = crate::motion::enabled().then(|| (Instant::now(), visibility));
    }

    pub(super) fn flows_visibility(&self) -> f32 {
        let target = if self.flows_open { 1. } else { 0. };
        self.flows_transition.map_or(target, |(since, from)| {
            crate::motion::lerp(
                from,
                target,
                crate::motion::progress(since, crate::motion::FADE),
            )
        })
    }

    /// What Automations cover is out of sight while they are open, and back in sight after: the
    /// plugins hear it (FluxGram notifies about a chat whose tab is behind them), and the journal on
    /// the right lets the cards show in the corner. The left island's window follows as the window
    /// draws ([`Self::sync_left_in_sight`]).
    fn sync_covered(&mut self, cx: &mut Context<Self>) {
        self.sync_tabs_in_sight(cx);
        let in_sight = !self.flows_open;
        // The journal floats over Automations too: it stays in sight.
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

    /// A plugin's tab is drawn only while it is the active one and Automations don't cover the
    /// editor: its elements' places (a picker under one) count then. A tab of a window with tabs
    /// is in sight then too (API 0.5).
    pub(super) fn sync_tabs_in_sight(&mut self, cx: &mut Context<Self>) {
        let mut in_sight = Vec::new();
        for (position, tab) in self.tabs.iter().enumerate() {
            if let TabItem::Plugin(key, view) = &tab.item {
                let shown = !self.flows_open && position == self.active;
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
    ) -> Entity<crate::flows_view::FlowsView> {
        let root = self.root.clone();
        self.flows_view
            .get_or_insert_with(|| cx.new(|cx| crate::flows_view::FlowsView::new(root, cx)))
            .clone()
    }

    /// Opens a flow run's agent session in an editor chat tab ("Chat ↗" in Pulse).
    pub(crate) fn open_flow_session_tab(
        &mut self,
        session: Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_flows(window, cx);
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
        self.insert_tab(TabItem::Claude(chat), subscriptions, None, window, cx);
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
            self.leave_flows(window, cx);
        }
        self.pending_left = None;
        if self.console_open {
            let (tree, commit) = self.left_before_console;
            self.console_open = false;
            self.tree_open = tree && self.file_tree.is_some();
            self.commit_open = commit && self.commit_panel.is_some();
        }
        if self.left_plugin.is_none() {
            self.left_before_plugin = (self.tree_open, self.commit_open);
        }
        self.tree_open = false;
        self.commit_open = false;
        self.left_plugin = Some(key);
        if focus {
            window.focus(&view.focus_handle(cx));
        }
        cx.notify();
    }

    /// The plugin's window of the left island goes; the tree or the commit window it replaced
    /// comes back, and the keyboard, if it was there, goes to the editor.
    pub(super) fn hide_left_plugin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.left_plugin.is_none() {
            return;
        }
        let focused = self.left_plugin_focused(window, cx);
        self.left_plugin = None;
        let (tree, commit) = self.left_before_plugin;
        self.tree_open = tree && self.file_tree.is_some();
        self.commit_open = commit && self.commit_panel.is_some();
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        self.revealed = None;
        self.reveal_active(cx);
        cx.notify();
    }

    /// The keyboard is in the plugin's window of the left island.
    fn left_plugin_focused(&self, window: &Window, cx: &App) -> bool {
        self.left_plugin
            .and_then(|key| self.plugin_tool_view(key, cx))
            .is_some_and(|view| view.read(cx).contains_focus(window, cx))
    }

    /// The plugin of the left island's window hears when it comes into sight and when it goes
    /// (its icon, the console over it, the tree in its place, Automations over the islands):
    /// checked as the window draws.
    pub(super) fn sync_left_in_sight(&mut self, cx: &mut Context<Self>) {
        let shown = match self.left_tool() {
            Some(LeftTool::Plugin(key)) if !self.flows_open => Some(key),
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
        if self.console_open {
            Some(LeftTool::Console)
        } else if let Some(key) = self.left_plugin {
            Some(LeftTool::Plugin(key))
        } else if self.commit_open && self.commit_panel.is_some() {
            Some(LeftTool::Commit)
        } else {
            (self.tree_open && self.file_tree.is_some()).then_some(LeftTool::Tree)
        }
    }

    /// The tree follows the active tab: its file is revealed and selected. Called when the tab
    /// changes and on any editor change; the tree is touched only when the file has changed.
    pub(super) fn reveal_active(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.tree_panel().filter(|_| self.tree_open) else {
            return;
        };
        let path = self
            .active_editor()
            .and_then(|editor| editor.read(cx).document.path().map(Path::to_path_buf));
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
                    &[&crate::keymap::shortcut("workspace::Open", "cmd-o")],
                )
                .into(),
                cx,
            );
        };
        // Behind Automations: the tree comes into sight as it was, not hidden by the toggle.
        if self.leave_flows(window, cx) && self.left_tool() == Some(LeftTool::Tree) {
            return;
        }
        let focused = panel.focus_handle(cx).contains_focused(window, cx);
        // The commit window gives its place back to the tree, and its focus with it: a hidden panel
        // that keeps focus would take the keys away — gpui finds no path from it to the window, and
        // ⌘0, ⌘K and the rest go nowhere.
        if self.commit_open || self.console_open || self.left_plugin.is_some() {
            let commit_focused = self
                .commit_panel
                .as_ref()
                .is_some_and(|handle| handle.panel.read(cx).contains_focus(window, cx))
                || self.claude_console.read(cx).contains_focus(window, cx)
                || self.left_plugin_focused(window, cx);
            self.commit_open = false;
            self.console_open = false;
            self.left_plugin = None;
            self.tree_open = true;
            if commit_focused {
                window.focus(&panel.focus_handle(cx));
            }
            self.revealed = None;
            self.reveal_active(cx);
            return cx.notify();
        }
        self.tree_open = !self.tree_open;
        if !self.tree_open && focused {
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
                    &[&crate::keymap::shortcut("workspace::Open", "cmd-o")],
                )
                .into(),
                cx,
            );
        };
        self.leave_flows(window, cx);
        let handle = panel.focus_handle(cx);
        if self.tree_open && handle.contains_focused(window, cx) {
            return self.focus_active(window, cx);
        }
        self.commit_open = false;
        self.console_open = false;
        self.left_plugin = None;
        if !self.tree_open {
            self.tree_open = true;
            self.revealed = None;
            self.reveal_active(cx);
        }
        window.focus(&handle);
        cx.notify();
    }
}
