use std::path::PathBuf;
use std::time::Duration;

use flux_core::{Document, Selection};
use gpui::{App, AppContext, Context, Window, point};

use super::areas::read_working_copy;
use super::islands::BottomTool;
use super::structs::layout_key::LayoutKey;
use super::windows::{other_project_windows, remember_open_projects};
use super::{OpenError, Source, Tab, TabItem, Workspace, canonical, is_modified, read_document};
use crate::agents;
use crate::base::settings::FirstPanel;
use crate::base::theme;
use crate::media::image_view::{self, ImageSource, ImageView};
use crate::project::state::{
    self, LeftIsland, OpenProjects, ProjectState, RightIsland, SavedBounds, SavedPluginTab,
    SavedTab, SavedWindow,
};

/// The project's state is saved this long after its tabs or layout changed (part 10.1): a burst of
/// changes is one write, and a crash loses little.
const STATE_SAVE_DELAY: Duration = Duration::from_millis(1500);

/// A saved tab's file; a picture isn't read as a document: `restore_tabs` opens it in its tab.
fn read_tab(path: PathBuf) -> Result<Document, OpenError> {
    if image_view::is_image(&path) {
        let reason = "a picture".into();
        return Err(OpenError {
            path,
            reason,
            binary: true,
        });
    }
    read_document(path)
}

impl Workspace {
    /// Brings the project's window back as it was left (part 10.1): the islands at once, the
    /// documents once read in the background, with their carets and scroll. `files` (the command
    /// line, ⌘O) open after them and come forward.
    pub(super) fn restore_state(
        &mut self,
        state: Option<ProjectState>,
        files: Vec<PathBuf>,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restore_debug(
            state
                .as_ref()
                .map(|state| state.debug.clone())
                .unwrap_or_default(),
            cx,
        );
        let Some(state) = state else {
            self.first_layout(cx);
            if !files.is_empty() {
                self.open_paths(files, source, window, cx);
            }
            return;
        };
        self.restore_layout(&state, window, cx);
        self.areas
            .restore(state.focused_area, state.area_widths, state.chats);
        if state.tabs.is_empty() && state.diffs.is_empty() {
            self.restore_plugin_tabs(&state.plugin_tabs, window, cx);
            if !files.is_empty() {
                self.open_paths(files, source, window, cx);
            }
            return;
        }
        let (plugin_tabs, diffs) = (state.plugin_tabs, state.diffs);
        self.restoring = true;
        self.loading += 1;
        let tabs = state.tabs;
        let active = state.active;
        let paths: Vec<PathBuf> = tabs.iter().map(|tab| tab.path.clone()).collect();
        let changed: Vec<PathBuf> = diffs.iter().map(|diff| diff.path.clone()).collect();
        let read = cx.background_executor().spawn(async move {
            let documents: Vec<_> = paths.into_iter().map(read_tab).collect();
            let copies: Vec<_> = changed.iter().map(|path| read_working_copy(path)).collect();
            (documents, copies)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (results, copies) = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                this.restoring = false;
                this.restore_tabs(&tabs, active, results, window, cx);
                this.restore_plugin_tabs(&plugin_tabs, window, cx);
                this.restore_diffs(&diffs, copies, window, cx);
                if !files.is_empty() {
                    this.open_paths(files, source, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// A project with no state of its own opens as the settings say: with the console of the
    /// agents on the left, over the tree, or with its files.
    fn first_layout(&mut self, cx: &App) {
        let panels = crate::base::settings::panels(cx);
        if self.root.is_none() || panels.first != FirstPanel::Agents || !agents::enabled(cx) {
            return;
        }
        if panels.console {
            self.left.restore_console();
        } else {
            self.left.set_tree(false);
        }
    }

    /// The user has just chosen what a project opens with (What's New): the window shows it now, what
    /// is open in it stays.
    pub(crate) fn lay_out_as_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panels = crate::base::settings::panels(cx);
        let agents = panels.first == FirstPanel::Agents && agents::enabled(cx);
        if agents && panels.console {
            return self.show_console(window, cx);
        }
        if self.left.console_open() {
            self.hide_console(window, cx);
        }
        if self.file_tree.is_some() && (agents || self.left_tool().is_none()) {
            self.left.set_tree(!agents);
        }
        cx.notify();
    }

    /// The islands as they were: the tree or the commit window, the terminal panel (a new shell in
    /// the project), the tool window on the right. The keyboard stays in the editor area.
    fn restore_layout(
        &mut self,
        state: &ProjectState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match state.left {
            LeftIsland::Tree => {}
            LeftIsland::Commit if self.file_tree.is_some() => {
                self.commit_panel(window, cx);
                self.left.restore_commit();
            }
            LeftIsland::Claude if agents::enabled(cx) => self.left.restore_console(),
            // A plugin's window comes once the plugins are found; the island waits empty.
            LeftIsland::Plugin => {
                let saved = state
                    .left_plugin
                    .as_ref()
                    .map(|saved| (saved.plugin.clone().into(), saved.window.clone().into()));
                self.left.restore_plugin(saved);
            }
            LeftIsland::Commit | LeftIsland::Claude | LeftIsland::Hidden => {
                self.left.set_tree(false)
            }
        }
        if state.terminal && !self.terminal_open {
            self.open_bottom(BottomTool::Terminal);
            if self.terminal_panel.read(cx).is_empty() {
                self.terminal_panel
                    .update(cx, |panel, cx| panel.new_terminal(window, cx));
            }
        }
        // Over the terminals: they are what it leaves when it hides.
        if state.problems {
            self.open_bottom(BottomTool::Problems);
        }
        if state.right == Some(RightIsland::Notifications) {
            self.open_journal(window, cx)
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// The saved documents, read: tabs after those open now, in their order, with the caret and the
    /// scroll they had; the one that was active comes forward. A file that is gone is left out
    /// without a word, as JetBrains IDEs do; one already open keeps its tab.
    fn restore_tabs(
        &mut self,
        tabs: &[SavedTab],
        active: Option<usize>,
        results: Vec<Result<Document, OpenError>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let first = self.tabs.len();
        let mut activate = None;
        // The chat that had the keyboard is back before the documents: they come behind it.
        let chat_forward = active.is_none() && self.areas.untouched() && self.chat_in_front();
        for (index, (saved, result)) in tabs.iter().zip(results).enumerate() {
            if image_view::is_image(&saved.path) {
                if !saved.path.is_file() {
                    continue;
                }
                let source = ImageSource::File(canonical(&saved.path));
                let open = self.tabs.iter().any(|tab| {
                    tab.item
                        .image()
                        .is_some_and(|view| view.read(cx).source() == &source)
                });
                if open {
                    continue;
                }
                let view = cx.new(|cx| ImageView::new(source, cx));
                let subscriptions = self.image_tab_subscriptions(&view, window, cx);
                if saved.shown {
                    self.areas.show(saved.area, view.entity_id());
                }
                self.tabs.push(Tab {
                    item: TabItem::Image(view),
                    area: saved.area,
                    pinned: saved.pinned,
                    _subscriptions: subscriptions,
                });
                if active == Some(index) {
                    activate = Some(self.tabs.len() - 1);
                }
                continue;
            }
            let Ok(document) = result else {
                continue;
            };
            let open = document.path().is_some_and(|path| {
                let path = canonical(path);
                self.editors(cx).iter().any(|editor| {
                    editor.read(cx).document().path().map(canonical).as_ref() == Some(&path)
                })
            });
            if open {
                continue;
            }
            let editor = self.new_editor(document, window, cx);
            editor.update(cx, |editor, cx| {
                let position = editor.position(saved.line, saved.column);
                editor
                    .document_mut()
                    .set_selection(Selection::point(position));
                editor.set_scroll_offset(point(0., saved.scroll * theme::line_height()));
                editor.clear_autoscroll();
                cx.notify();
            });
            let subscriptions = self.editor_tab_subscriptions(&editor, cx);
            if saved.shown {
                self.areas.show(saved.area, editor.entity_id());
            }
            self.tabs.push(Tab {
                item: TabItem::Editor(editor),
                area: saved.area,
                pinned: saved.pinned,
                _subscriptions: subscriptions,
            });
            if active == Some(index) {
                activate = Some(self.tabs.len() - 1);
            }
        }
        let index = activate.or_else(|| self.areas.starting_tab(&self.tab_places(), first));
        let index = self.pins_first(index);
        if let Some(index) = index.filter(|_| !chat_forward) {
            self.notice = None;
            self.activate_unless_covered(index, window, cx);
        }
        cx.notify();
    }

    /// The tabs of plugins' windows with tabs (API 0.5) as the project's state kept them, at their
    /// places among the documents' tabs; the one that was active comes forward. Each is empty
    /// until its plugin fills it as it comes into sight (or says why it can't).
    fn restore_plugin_tabs(
        &mut self,
        saved: &[SavedPluginTab],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if saved.is_empty() {
            return;
        }
        let was_empty = self.tabs.is_empty();
        let mut saved: Vec<&SavedPluginTab> = saved.iter().collect();
        saved.sort_by_key(|tab| tab.index);
        let mut activate = None;
        for tab in saved {
            let key = self.plugins.update(cx, |store, cx| {
                store.restore_tab(&tab.window.plugin, &tab.window.window, &tab.title, cx)
            });
            let Some(key) = key.filter(|key| self.index_of_plugin_tab(*key).is_none()) else {
                continue;
            };
            let Some(view) = self.plugin_tool_view(key, cx) else {
                continue;
            };
            let at = tab.index.min(self.tabs.len());
            if !was_empty && at <= self.active {
                self.active += 1;
            }
            if tab.shown {
                self.areas.show(tab.area, view.entity_id());
            }
            self.tabs.insert(
                at,
                Tab {
                    item: TabItem::Plugin(key, view),
                    area: tab.area,
                    pinned: tab.pinned,
                    _subscriptions: Vec::new(),
                },
            );
            if tab.active {
                activate = Some(key);
            }
        }
        let index = activate
            .and_then(|key| self.index_of_plugin_tab(key))
            .or_else(|| self.come_into_sight(was_empty));
        let index = self.pins_first(index);
        if let Some(index) = index {
            self.notice = None;
            self.activate_unless_covered(index, window, cx);
        }
        cx.notify();
    }

    /// The project's state as the window shows it now.
    fn capture_state(&self, cx: &App) -> ProjectState {
        let mut tabs = Vec::new();
        let mut active = None;
        let mut plugin_tabs = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            let area = tab.area;
            // The active tab says it by itself; the rest is written only with several areas.
            let shown = index != self.active && self.areas.is_shown(area, tab.item.entity_id());
            // A tab of a plugin's window with tabs: its plugin, its name and its title.
            if let Some(key) = tab.item.plugin_tool() {
                let store = self.plugins.read(cx);
                // Not a tab the plugin keeps out (API 0.5: a hidden chat's).
                if let Some(tool) = store
                    .tool_window(key)
                    .filter(|tool| tool.tab_of.is_some() && store.restorable(tool))
                {
                    plugin_tabs.push(SavedPluginTab {
                        window: SavedWindow {
                            plugin: tool.plugin.to_string(),
                            window: tool.id.to_string(),
                        },
                        title: tool.title.to_string(),
                        index: tabs.len() + plugin_tabs.len(),
                        active: index == self.active,
                        area,
                        shown,
                        pinned: tab.pinned,
                    });
                }
                continue;
            }
            // A picture's file comes back as a picture.
            if let Some(path) = tab.item.image().and_then(|view| view.read(cx).path()) {
                if index == self.active {
                    active = Some(tabs.len());
                }
                tabs.push(SavedTab {
                    path: path.to_path_buf(),
                    area,
                    shown,
                    pinned: tab.pinned,
                    ..Default::default()
                });
                continue;
            }
            let Some(editor) = tab.item.editor() else {
                continue;
            };
            let editor = editor.read(cx);
            let Some(path) = editor.document().path() else {
                continue;
            };
            let text = editor.document().text();
            let head = editor
                .document()
                .selection()
                .primary()
                .head
                .min(text.len_chars());
            let line = text.char_to_line(head);
            if index == self.active {
                active = Some(tabs.len());
            }
            tabs.push(SavedTab {
                path: path.to_path_buf(),
                line,
                column: head - text.line_to_char(line),
                scroll: (editor.scroll_offset().y / theme::line_height()).max(0.),
                area,
                shown,
                pinned: tab.pinned,
            });
        }
        let left_plugin = self.left.plugin().and_then(|key| {
            let tool = self.plugins.read(cx).tool_window(key)?;
            Some(SavedWindow {
                plugin: tool.plugin.to_string(),
                window: tool.id.to_string(),
            })
        });
        let left = self.left.saved(left_plugin.is_some());
        let right = self.journal_open.then_some(RightIsland::Notifications);
        ProjectState {
            tabs,
            diffs: self.saved_diffs(cx),
            active,
            focused_area: self.areas.focused(),
            area_widths: self.areas.widths(),
            chats: self.chat_places(cx),
            left,
            left_plugin: left_plugin.filter(|_| left == LeftIsland::Plugin),
            plugin_tabs,
            terminal: self.terminal_open && !self.git_open,
            problems: self.problems_open,
            right,
            debug: self.debug.debugger.read(cx).saved(),
            bounds: self.window_bounds.map(SavedBounds::from_window),
        }
    }

    /// The tabs a context keeps (part 10.3, [`crate::project::task_contexts`]): the documents and pictures,
    /// as the project's state keeps them, and Claude's chats in the editor's tabs by their sessions.
    pub(crate) fn context_tabs(&self, cx: &App) -> crate::project::task_contexts::Tabs {
        let state = self.capture_state(cx);
        let mut chats = Vec::new();
        let mut active_chat = None;
        for (index, tab) in self.tabs.iter().enumerate() {
            let Some(chat) = tab.item.claude() else {
                continue;
            };
            let session = chat.read(cx).session().read(cx);
            let Some(id) = session.session_id() else {
                continue;
            };
            if index == self.active {
                active_chat = Some(id.to_string());
            }
            chats.push(crate::project::task_contexts::SavedChat {
                session: id.to_string(),
                title: session.title().to_string(),
            });
        }
        crate::project::task_contexts::Tabs {
            files: state.tabs,
            active: state.active,
            chats,
            active_chat,
        }
    }

    /// Closes the tabs a context switch takes away (part 10.3): documents without unsaved changes,
    /// pictures, and Claude's chats in tabs whose sessions aren't working (they end; a context
    /// brings them back). Documents with changes, running chats, terminals, diffs and merges stay.
    pub(crate) fn close_context_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut sessions = Vec::new();
        for index in (0..self.tabs.len()).rev() {
            let close = match &self.tabs[index].item {
                TabItem::Editor(editor) => !is_modified(editor, cx),
                TabItem::Image(_) => true,
                TabItem::Agent(chat) => {
                    let session = chat.read(cx).session().clone();
                    if !session.read(cx).model().is_working() {
                        sessions.push(session);
                    }
                    false
                }
                _ => false,
            };
            if close {
                self.remove_tab_at(index, window, cx);
            }
        }
        // A chat's tab goes with its session (`AgentStoreEvent::SessionRemoved`).
        for session in sessions {
            self.claude
                .update(cx, |store, cx| store.close_session(&session, cx));
        }
        self.schedule_state_save(cx);
        cx.notify();
    }

    /// Opens a context's documents and pictures (part 10.3): read in the background, then tabs after
    /// the open ones, with their carets and scroll; the one that was active comes forward — or the
    /// chat of `active_chat`, when it is back already.
    pub(crate) fn open_saved_tabs(
        &mut self,
        tabs: Vec<SavedTab>,
        active: Option<usize>,
        active_chat: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if tabs.is_empty() {
            return;
        }
        self.loading += 1;
        let paths: Vec<PathBuf> = tabs.iter().map(|tab| tab.path.clone()).collect();
        let read = cx
            .background_executor()
            .spawn(async move { paths.into_iter().map(read_tab).collect::<Vec<_>>() });
        cx.spawn_in(window, async move |this, cx| {
            let results = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                this.restore_tabs(&tabs, active, results, window, cx);
                // A chat was the active tab: it stays so when it came back first.
                let chat = active_chat.as_deref().and_then(|id| {
                    this.tabs.iter().position(|tab| {
                        tab.item.claude().is_some_and(|chat| {
                            chat.read(cx).session().read(cx).session_id() == Some(id)
                        })
                    })
                });
                if let Some(index) = chat {
                    this.activate_unless_covered(index, window, cx);
                }
                this.schedule_state_save(cx);
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn layout_key(&self) -> LayoutKey {
        LayoutKey {
            tabs: self.tab_places(),
            pinned: self.tabs.iter().map(|tab| tab.pinned).collect(),
            active: self.active,
            shown: self.areas.in_sight(),
            widths: self.areas.widths(),
            islands: [
                self.left.tree_open(),
                self.left.commit_open(),
                self.left.console_open(),
                self.terminal_open,
                self.git_open,
                self.problems_open,
            ],
            left: self.left.plugin(),
            right: self.right_tool,
        }
    }

    /// Writes the project's state if it changed since it was last written.
    pub(crate) fn save_state(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.restoring {
            return;
        }
        let state = self.capture_state(cx);
        if self.saved_state.as_ref() == Some(&state) {
            return;
        }
        state::save(&root, &state);
        self.saved_state = Some(state);
    }

    /// The project closes: its state is saved, without what its texts didn't save.
    pub(super) fn save_last_state(&mut self, cx: &mut Context<Self>) {
        self.let_go_of_edits(cx);
        self.save_state(cx);
    }

    /// Saves the state in a moment: the tabs or the islands changed.
    pub(super) fn schedule_state_save(&mut self, cx: &mut Context<Self>) {
        if self.root.is_none() || self.restoring {
            return;
        }
        self.state_save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STATE_SAVE_DELAY).await;
            this.update(cx, |this, cx| this.save_state(cx)).ok();
        }));
    }

    /// The user closes the window: its project's state is saved, and the project is no longer
    /// among the open ones — unless this is the last window, whose closing quits Flux: its project
    /// opens again at the next launch.
    pub(super) fn window_closing(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.save_last_state(cx);
        let closing = window.window_handle().window_id();
        if other_project_windows(window, cx) {
            cx.defer(move |cx| remember_open_projects(Some(closing), cx));
        } else {
            state::set_open_projects(&OpenProjects {
                roots: self.root.iter().cloned().collect(),
                active: self.root.clone(),
            });
        }
    }
}
