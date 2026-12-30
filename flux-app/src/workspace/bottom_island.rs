use std::path::{Path, PathBuf};

use gpui::{App, Context, Entity, SharedString, Subscription, Window, prelude::*};

use super::islands::BottomTool;
use super::structs::git_window_handle::GitWindowHandle;
use super::{Location, TabItem, Workspace, contains_focus};
use crate::base::icons::IconName;
use crate::base::input_dialog::InputDialog;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::frame::launchpad::Tool;
use crate::git::log::GitLogView;
use crate::git::window::{GitWindow, GitWindowEvent, LogWindow};
use crate::i18n::tr;
use crate::terminal::api::{TerminalGroupEvent, TerminalLink, TerminalPanelEvent};
use crate::terminal::{TerminalGroup, TerminalPanel};

impl Workspace {
    /// All terminal tabs of the window: the panel's, then those in the editor area.
    pub(crate) fn terminal_groups(&self, cx: &App) -> Vec<Entity<TerminalGroup>> {
        let mut groups = self.terminal_panel.read(cx).groups();
        groups.extend(
            self.tabs
                .iter()
                .filter_map(|tab| tab.item.terminal().cloned()),
        );
        groups
    }

    // --- Git window ---

    /// The Git window, made on first use.
    fn git_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<GitWindow> {
        if let Some(handle) = &self.git_window {
            return handle.window.clone();
        }
        let git = self.git.clone();
        let height = self.bottom_height.clone();
        let git_window = cx.new(|cx| GitWindow::new(git, height, window, cx));
        let subscriptions = [
            cx.observe(&git_window, |_, _, cx| cx.notify()),
            cx.subscribe_in(&git_window, window, Self::on_git_window_event),
        ];
        self.git_window = Some(GitWindowHandle {
            window: git_window.clone(),
            _subscriptions: subscriptions,
        });
        git_window
    }

    fn on_git_window_event(
        &mut self,
        _: &Entity<GitWindow>,
        event: &GitWindowEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            GitWindowEvent::Empty => self.hide_git_window(window, cx),
            GitWindowEvent::Enlarge => self.open_log_window(window, cx),
            GitWindowEvent::Dock => self.dock_log_window(window, cx),
            GitWindowEvent::MoveToPanel { view, index } => {
                self.move_log_to_panel(view.clone(), Some(*index), window, cx)
            }
        }
    }

    /// The tabs of the Git window in a big one over the workspace.
    fn open_log_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let git_window = self.git_window(window, cx);
        self.git_open = false;
        // The island is out of sight when the window closes: the editor gets the focus then.
        self.focus_active(window, cx);
        self.toggle_dialog(window, cx, move |window, cx| {
            LogWindow::new(git_window, window, cx)
        });
    }

    /// The tabs go from the big window back under the editor.
    fn dock_log_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.modal_view::<LogWindow>() else {
            return;
        };
        view.update(cx, |view, cx| view.give_back(cx));
        self.dismiss_modal(window, cx);
        self.open_bottom(BottomTool::Git);
        let git_window = self.git_window(window, cx);
        git_window.update(cx, |git_window, cx| git_window.focus(window, cx));
        cx.notify();
    }

    /// The Git window comes into sight: it is already, when it is a big one; another big window
    /// (a comparison, "Changes") gives way to the island.
    fn show_git_island(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.modal_is::<LogWindow>() {
            self.dismiss_big_window(window, cx);
            self.open_bottom(BottomTool::Git);
        }
        cx.notify();
    }

    /// The repository the log starts with: the active file's, or the first one.
    fn log_repo(&self, cx: &App) -> Option<usize> {
        let git = self.git.read(cx);
        if git.repos().is_empty() {
            return None;
        }
        Some(
            self.active_path(cx)
                .and_then(|path| git.repo_index(&path))
                .unwrap_or(0),
        )
    }

    /// The repository log's view: in the Git window, or a tab of the editor area; made (in the
    /// window) if there is none.
    fn log_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<GitLogView>> {
        if let Some(view) = self
            .tabs
            .iter()
            .filter_map(|tab| tab.item.log())
            .find(|view| *view.read(cx).scope() == crate::git::log::LogScope::All)
        {
            return Some(view.clone());
        }
        let git_window = self.git_window(window, cx);
        if let Some(view) = git_window.read(cx).log_view(cx) {
            return Some(view);
        }
        let repo = self.log_repo(cx)?;
        Some(git_window.update(cx, |git_window, cx| git_window.new_log(repo, window, cx)))
    }

    /// Shows a view of the Git window: its tab in the editor area, or the window with it.
    fn reveal_log(
        &mut self,
        view: &Entity<GitLogView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.index_of_log(view) {
            return self.activate(index, window, cx);
        }
        self.uncover(window, cx);
        let git_window = self.git_window(window, cx);
        self.show_git_island(window, cx);
        git_window.update(cx, |git_window, cx| {
            git_window.activate_view(view, window, cx)
        });
        cx.notify();
    }

    /// ⌘9, as the Git tool window of JetBrains IDEs: shows the window with the log focused; from
    /// the window, hides it.
    pub(super) fn toggle_git_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_is::<LogWindow>() {
            return self.dismiss_modal(window, cx);
        }
        self.uncover(window, cx);
        let focused = self
            .git_window
            .as_ref()
            .is_some_and(|handle| handle.window.read(cx).contains_focus(window, cx));
        if self.git_open && focused {
            return self.hide_git_window(window, cx);
        }
        if self.git.read(cx).repos().is_empty() && self.git_window.is_none() {
            // A project just opened: its repositories are still being looked for.
            if self.git.read(cx).is_discovering() {
                return;
            }
            let notification = Notification::info(tr("The project has no Git repository")).body(
                tr("Open a folder with a repository: the log shows its history."),
            );
            return self.notify(notification, cx);
        }
        let git_window = self.git_window(window, cx);
        if git_window.read(cx).is_empty() {
            match self.log_view(window, cx) {
                // The log lives in the editor area: the window stays as it is, the tab comes forward.
                Some(view) if self.index_of_log(&view).is_some() => {
                    return self.reveal_log(&view, window, cx);
                }
                _ => {}
            }
        }
        self.open_bottom(BottomTool::Git);
        git_window.update(cx, |git_window, cx| git_window.focus(window, cx));
        cx.notify();
    }

    /// ⇧Esc in the Git window, or its last tab gone: the window hides, focus goes to the editor.
    pub(super) fn hide_git_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_is::<LogWindow>() {
            return self.dismiss_modal(window, cx);
        }
        let focused = self
            .git_window
            .as_ref()
            .is_some_and(|handle| handle.window.read(cx).contains_focus(window, cx));
        self.git_open = false;
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Show Commit in Log: the log of the repository with the commit selected.
    pub(super) fn show_commit_in_log(
        &mut self,
        repo: usize,
        oid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.log_view(window, cx) else {
            return;
        };
        self.reveal_log(&view, window, cx);
        view.update(cx, |view, cx| {
            if view.repo() != repo {
                window.dispatch_action(Box::new(crate::git::log::SetRepo { repo }), cx);
            }
            view.show_commit(oid, window, cx)
        });
    }

    /// The history of a file or of its lines: a tab of the Git window.
    pub(super) fn show_history(
        &mut self,
        path: &Path,
        lines: Option<(u32, u32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The log is the first tab, whatever the window opens with.
        self.log_view(window, cx);
        // A history tab already in the editor area comes forward.
        let git_window = self.git_window(window, cx);
        let view = git_window.update(cx, |git_window, cx| {
            git_window.show_history(path, lines, window, cx)
        });
        match view {
            Some(_) => self.show_git_island(window, cx),
            None => self.show_message(tr("The file isn’t in a Git repository").into(), cx),
        }
    }

    pub(super) fn index_of_log(&self, view: &Entity<GitLogView>) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.item.log() == Some(view))
    }

    /// A tab of the Git window moves to the editor area at `index` (by default, next to the active
    /// tab) and gets focus. A window left empty hides.
    pub(super) fn move_log_to_editor(
        &mut self,
        view: Entity<GitLogView>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(handle) = &self.git_window else {
            return;
        };
        let git_window = handle.window.clone();
        if !git_window.update(cx, |git_window, cx| git_window.remove_view(&view, cx)) {
            return;
        }
        if git_window.read(cx).is_empty() {
            self.git_open = false;
        }
        let subscriptions = vec![cx.observe(&view, |_, _, cx| cx.notify())];
        self.insert_tab(TabItem::Log(view), subscriptions, index, window, cx);
    }

    /// "Move to Editor" in the Git window: its active tab.
    pub(super) fn move_log_tab_to_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self
            .git_window
            .as_ref()
            .and_then(|handle| handle.window.read(cx).active_view());
        if let Some(view) = view {
            self.move_log_to_editor(view, None, window, cx);
        }
    }

    /// A tab of the editor area moves back to the Git window at `index` (by default, at the end).
    pub(super) fn move_log_to_panel(
        &mut self,
        view: Entity<GitLogView>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.index_of_log(&view) else {
            return;
        };
        self.remove_tab_at(tab, window, cx);
        let git_window = self.git_window(window, cx);
        self.open_bottom(BottomTool::Git);
        git_window.update(cx, |git_window, cx| {
            git_window.add_view(view, index, window, cx)
        });
        cx.notify();
    }

    /// A Git window tab dropped on the tab strip: one already here moves along it.
    pub(super) fn drop_log(
        &mut self,
        view: Entity<GitLogView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.take_tab_drop();
        match self.index_of_log(&view) {
            Some(from) => self.move_tab(from, index, window, cx),
            None => self.move_log_to_editor(view, Some(index), window, cx),
        }
    }

    // --- Terminal ---

    /// ⌥F12, as the Terminal tool window in JetBrains IDEs: shows the panel and focuses the
    /// terminal (starting one in an empty panel); from the terminal, hides the panel.
    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        if self.terminal_open && self.terminal_panel.read(cx).contains_focus(window, cx) {
            return self.hide_terminal(window, cx);
        }
        self.show_terminal(window, cx);
    }

    pub(super) fn toggle_launchpad_terminal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tool_open(Tool::Terminal, cx) {
            return self.hide_terminal(window, cx);
        }
        self.uncover(window, cx);
        self.show_terminal(window, cx);
    }

    fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel
            .update(cx, |panel, cx| panel.focus(window, cx));
        cx.notify();
    }

    /// ⇧Esc in the terminal, or the last terminal closed: the panel hides, focus goes to the editor.
    pub(super) fn hide_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.terminal_panel.read(cx).contains_focus(window, cx);
        self.terminal_open = false;
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// ⌘T: a new terminal tab in the panel.
    pub(super) fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel
            .update(cx, |panel, cx| panel.new_terminal(window, cx));
        cx.notify();
    }

    pub(super) fn on_terminal_panel_event(
        &mut self,
        _: &Entity<TerminalPanel>,
        event: &TerminalPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TerminalPanelEvent::Empty => self.hide_terminal(window, cx),
            TerminalPanelEvent::OpenLink(link) => self.open_terminal_link(link, window, cx),
            TerminalPanelEvent::MoveToPanel { group, index } => {
                self.move_terminal_to_panel(group.clone(), Some(*index), window, cx)
            }
            TerminalPanelEvent::Rename(group) => self.rename_terminal(group.clone(), window, cx),
            TerminalPanelEvent::ShellFailed(reason) => self.shell_failed(reason, cx),
        }
    }

    /// Asks for a tab's name (a terminal's tab in the panel; in the editor area — its menu). An empty one brings the
    /// program's back.
    pub(super) fn rename_terminal(
        &mut self,
        group: Entity<TerminalGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = group.read(cx).title(cx);
        self.toggle_dialog(window, cx, move |window, cx| {
            InputDialog::new(
                IconName::Pencil,
                tr("Rename Tab"),
                tr("Tab name"),
                window,
                cx,
            )
            .note(tr("An empty name brings the program’s name back"), &[])
            .text(&name, cx)
            .confirm_label(tr("Rename"))
            .on_confirm(move |new, _, _, cx| {
                // The program's own name left as it was stays the program's.
                if new != name.as_ref() {
                    group.update(cx, |group, cx| group.rename(&new, cx));
                }
            })
        });
    }

    /// A terminal's shell didn't start (a broken `$SHELL`). The terminal itself says why and what to
    /// do, so the notification only goes to the history.
    fn shell_failed(&mut self, reason: &SharedString, cx: &mut Context<Self>) {
        let notification = Notification::error(tr("Couldn't start the shell"))
            .body(reason.clone())
            .group(NotificationGroup::Terminal)
            .quiet();
        self.notify(notification, cx)
    }

    /// Events of a terminal tab in the editor area.
    pub(super) fn on_terminal_tab_event(
        &mut self,
        group: &Entity<TerminalGroup>,
        event: &TerminalGroupEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            // Its last terminal ended: the tab goes away.
            TerminalGroupEvent::Empty => {
                if let Some(index) = self.index_of_terminal(group) {
                    self.remove_tab_at(index, window, cx);
                }
            }
            TerminalGroupEvent::TitleChanged => cx.notify(),
            // The tab in front is being looked at: no mark for it.
            TerminalGroupEvent::Bell => {
                if self.active_terminal().as_ref() == Some(group) {
                    group.update(cx, |group, cx| group.clear_bell(cx));
                }
                cx.notify();
            }
            TerminalGroupEvent::OpenLink(link) => self.open_terminal_link(link, window, cx),
            TerminalGroupEvent::ShellFailed(reason) => self.shell_failed(reason, cx),
        }
    }

    /// A terminal tab a plugin opened (part 8.2): into the panel, which shows, or among the editor's
    /// tabs. Without `focus` the keyboard stays where it was.
    pub(crate) fn add_plugin_terminal(
        &mut self,
        group: Entity<TerminalGroup>,
        in_editor: bool,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if in_editor && focus {
            return self.add_terminal_tab(group, None, window, cx);
        }
        if in_editor {
            let subscriptions = self.terminal_tab_subscriptions(&group, window, cx);
            return self.insert_tab_quietly(TabItem::Terminal(group), subscriptions, window, cx);
        }
        let focused = (!focus).then(|| window.focused(cx)).flatten();
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel
            .update(cx, |panel, cx| panel.add_group(group, None, window, cx));
        if let Some(focused) = focused {
            window.focus(&focused);
        }
        cx.notify();
    }

    /// Brings a terminal tab forward — the panel's (the panel shows) or the editor area's; `focus`
    /// — its terminal takes the keyboard. `false` if the window has no such tab.
    pub(crate) fn show_terminal_group(
        &mut self,
        group: &Entity<TerminalGroup>,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(index) = self.index_of_terminal(group) {
            // The keyboard can't stay in a tab that goes behind: then it goes with the shown one.
            let focused = (!focus && !self.typing_in_active_tab(window, cx))
                .then(|| window.focused(cx))
                .flatten();
            self.activate(index, window, cx);
            if let Some(focused) = focused {
                window.focus(&focused);
            }
            return true;
        }
        let shown = self
            .terminal_panel
            .update(cx, |panel, cx| panel.show_group(group, focus, window, cx));
        if shown {
            if focus {
                self.uncover(window, cx);
            }
            self.open_bottom(BottomTool::Terminal);
            cx.notify();
        }
        shown
    }

    /// A terminal tab moves from the panel to the editor area at `index` (by default, next to the
    /// active tab) and gets focus. A panel left empty hides.
    pub(super) fn move_terminal_to_editor(
        &mut self,
        group: Entity<TerminalGroup>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let removed = self
            .terminal_panel
            .update(cx, |panel, cx| panel.remove_group(&group, cx));
        if !removed {
            return;
        }
        if self.terminal_panel.read(cx).is_empty() {
            self.terminal_open = false;
        }
        self.add_terminal_tab(group, index, window, cx);
    }

    /// A terminal tab moves from the editor area to the panel at `index` (by default, after the
    /// panel's active tab); the panel shows and the tab gets focus.
    fn move_terminal_to_panel(
        &mut self,
        group: Entity<TerminalGroup>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.index_of_terminal(&group) else {
            return;
        };
        self.remove_tab_at(tab, window, cx);
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel
            .update(cx, |panel, cx| panel.add_group(group, index, window, cx));
        cx.notify();
    }

    /// The terminal tab that has focus, in the panel or in the editor area.
    fn focused_terminal(&self, window: &Window, cx: &App) -> Option<Entity<TerminalGroup>> {
        self.terminal_groups(cx)
            .into_iter()
            .find(|group| contains_focus(group, window, cx))
    }

    /// "Move to Editor" in the panel: the focused terminal tab, or the panel's active one.
    pub(super) fn move_to_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.terminal_panel.read(cx);
        let group = self
            .focused_terminal(window, cx)
            .filter(|group| panel.groups().contains(group))
            .or_else(|| panel.active_group());
        if let Some(group) = group {
            self.move_terminal_to_editor(group, None, window, cx);
        }
    }

    /// "Move to Panel" in a terminal of the editor area: its tab, or the active tab if it is a
    /// terminal.
    pub(super) fn move_to_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self
            .focused_terminal(window, cx)
            .filter(|group| self.index_of_terminal(group).is_some())
            .or_else(|| self.active_terminal());
        if let Some(group) = group {
            self.move_terminal_to_panel(group, None, window, cx);
        }
    }

    /// ⌘-click on a link in a terminal: a file opens at its line and column, a directory is shown
    /// in the tree, a URL opens in the browser.
    pub(super) fn open_terminal_link(
        &mut self,
        link: &TerminalLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match link {
            TerminalLink::File { path, line, column } => match line {
                Some(line) => {
                    let column = column.unwrap_or(1).saturating_sub(1) as usize;
                    let location = Location {
                        path: path.clone(),
                        line: (*line as usize).saturating_sub(1),
                        start: column,
                        end: column,
                    };
                    self.open_location(location, true, window, cx)
                }
                None => self.open_file(path.clone(), true, window, cx),
            },
            TerminalLink::Directory(path) => {
                if let Some(panel) = self.tree_panel() {
                    // The commit window gives its place to the tree, which shows the directory.
                    self.left.show_tree();
                    self.revealed = None;
                    panel.update(cx, |panel, cx| panel.reveal(path, cx));
                    cx.notify();
                }
            }
            TerminalLink::Url(url) => cx.open_url(url),
        }
    }

    /// A new terminal in `dir` (Open In ▸ Terminal of the editor's menu).
    pub(crate) fn open_terminal_in(
        &mut self,
        dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel.update(cx, |panel, cx| {
            panel.new_terminal_in(Some(dir), window, cx);
        });
        cx.notify();
    }

    /// The terminal panel redraws the window and reports its events.
    pub(super) fn terminal_subscriptions(
        terminal_panel: &Entity<TerminalPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe(terminal_panel, |_, _, cx| cx.notify()),
            cx.subscribe_in(terminal_panel, window, Self::on_terminal_panel_event),
        ]
    }
}
