//! Root view of the window: the file tree, tabs with documents and terminals, the terminal panel,
//! opening files, closing tabs and the window, and quitting, with prompts about unsaved changes and
//! running commands.

mod actions;
mod agent_actions;
mod agent_runs;
mod agent_tools;
mod areas;
mod board_debug;
mod board_host;
mod board_tools;
mod bottom_island;
mod chat_console;
mod chat_mentions;
mod chat_tabs;
mod chats;
mod chrome;
mod close;
mod debug;
mod debug_code;
mod debug_panel;
mod debug_tools;
mod editor_actions;
mod frame;
mod git_actions;
mod git_dialogs;
mod git_tabs;
mod home;
mod islands;
mod left_island;
mod library;
mod lsp;
mod lsp_edits;
mod lsp_navigation;
mod main_island;
mod media;
mod merge_window;
mod modals;
mod new_project;
mod open;
mod path_bar;
mod plugin_agent_sessions;
mod plugin_calls;
mod plugin_chats;
mod plugin_dialog;
mod plugin_editor;
mod plugin_form;
mod plugin_git;
mod plugin_host;
mod plugin_islands;
mod plugin_picker;
mod plugin_requests;
mod plugin_review;
mod plugin_tasks;
mod plugin_terminals;
mod plugin_updates;
mod problems;
mod run;
mod run_agent;
mod run_gutter;
mod run_panel;
mod run_tools;
#[cfg(feature = "scenario")]
mod scenario_agents;
mod state;
mod subagent_tools;
mod subagent_worktrees;
mod sync;
mod tab_bar;
mod tab_face;
mod tabs;
mod windows;
/// The enums of the window, one per file.
mod enums {
    pub(super) mod face_icon;
    pub(super) mod modal_kind;
    pub(super) mod processes;
    pub(super) mod source;
}
/// The structs of the window, one per file.
mod structs {
    pub(super) mod commit_panel_handle;
    pub(super) mod debug_tool;
    pub(super) mod git_window_handle;
    pub(super) mod home;
    pub(super) mod layout_key;
    pub(super) mod left_island;
    pub(super) mod live_board;
    pub(super) mod modal;
    pub(super) mod open_error;
    pub(super) mod open_reply;
    pub(super) mod quitting;
    pub(super) mod run_tool;
    pub(super) mod tree_panel;
    pub(super) mod workspace;
}

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_core::Document;
use flux_platform::paths::tilde;
use gpui::{
    Action, App, Context, Entity, FocusHandle, Focusable, KeyBinding, Render, SharedString,
    Subscription, Window, actions, div, prelude::*, px,
};

use crate::agents::AgentStore;
use crate::agents::console::AgentConsole;
use crate::base::components as ui;
use crate::base::find_bar;
use crate::base::keymap::KeyOs;
use crate::base::notification_center::NotificationCenter;
use crate::base::notifications;
use crate::base::tab_strip::{NextTab, PrevTab};
use crate::base::theme::{self, Theme};
use crate::editor::api::DiagnosticsChanged;
use crate::editor::diff_view::DiffView;
use crate::editor::find_bar::FindBar;
use crate::editor::lsp::LspStore;
use crate::editor::{self, Editor};
use crate::frame::notifications_panel::NotificationsPanel;
use crate::git::{GitEvent, GitStore};
use crate::i18n::{tr, trf};
use crate::plugins::{PluginStore, tools};
use crate::project::recent;
use crate::project::state as project_state;
use crate::search::project_search::ProjectSearch;
use crate::terminal::{TerminalGroup, TerminalPanel};

pub use crate::editor::api::Location;
pub use actions::{ActivateTab, OpenProject};
use areas::{AreaViews, TabArea, TabAreas, TabDrop};
#[cfg(doc)]
pub(crate) use enums::modal_kind::ModalKind;
use enums::processes::Processes;
use enums::source::Source;
use islands::{BottomTool, IslandGlide, IslandLook, LeftTool, RightTool};
pub(crate) use lsp::init_lsp_settings;
pub(crate) use plugin_host::init_plugin_host;
use structs::commit_panel_handle::CommitPanelHandle;
use structs::git_window_handle::GitWindowHandle;
use structs::home::Home;
use structs::layout_key::LayoutKey;
use structs::left_island::LeftIsland;
use structs::modal::Modal;
use structs::open_error::OpenError;
use structs::open_reply::OpenReply;
use structs::tree_panel::TreePanel;
pub use structs::workspace::Workspace;
use tab_face::{
    insertion_index, label, moved_index, plugin_tab_icon, status_text, tab_details, tab_face,
    tab_name, tab_shell, terminal_details,
};
use tabs::{Tab, TabItem, TabMenu};
pub(crate) use windows::{
    in_active_workspace, open_project_window, open_project_window_in_background,
    open_startup_windows, open_window, project_window, quit_to_update, remember_open_projects,
};
use windows::{
    last_window_quits, other_project_windows, quit, quit_requested, recent_projects, record_recent,
    save_windows, start_quit,
};

/// Actions that only make sense while an operation is in progress or something conflicts: the
/// notifications offering them close when that is over.
const OPERATION_ACTIONS: &[&str] = &[
    "git::ResolveConflicts",
    "git::ContinueOperation",
    "git::AbortOperation",
    "git::SkipCommit",
    "git::ContinueRepoOperation",
    "git::AbortRepoOperation",
    "git::SkipRepoCommit",
    "git::DropEmptiedCommit",
];
/// How long a status bar message stays while a terminal tab is active (an editor keeps its own until
/// the next edit).
const STATUS_MESSAGE_DURATION: Duration = Duration::from_secs(5);

actions!(
    workspace,
    [
        Open,
        NewFile,
        CloseTab,
        CloseWindow,
        Quit,
        LastTab,
        /// Windows: the title bar's menu (`Alt+\`), the menu bar's menus (part 10.9).
        ShowMainMenu,
        /// The start page over the window, or back to what it covers.
        ShowHome,
        /// "Start a New Project": the form with the project's name, folder and preset.
        NewProject,
        /// The light theme of the pair for the dark one, or back.
        ToggleAppearance,
    ]
);

pub fn init(cx: &mut App) {
    library::init(cx);
    bind_keys(cx);
    editor::problems::init(cx);
    editor_actions::install_highlighter_provider(cx);
    media::install_viewer_host(cx);
    cx.on_action(quit);
    // Quit in the Dock or its menu, logging out, restarting, shutting down (part 10.5): macOS waits
    // while the windows ask about their unsaved documents, as for ⌘Q (Flux's patch of gpui).
    cx.on_quit_requested(quit_requested);
    // Quitting (⌘Q, Quit in the Dock, logging out): every window saves its project's state, and the
    // open project windows are remembered for the next launch.
    cx.on_app_quit(|cx| {
        save_windows(cx);
        flux_agents::history::flush_chat_boards();
        // ChatGPT's app-servers end now, with what they started: left to close on their own, the
        // processes they started meanwhile would keep Flux "open" in the Dock after quitting.
        flux_codex::end_all_processes();
        async {}
    })
    .detach();
}

fn bind_keys(cx: &mut App) {
    let context = Some("Workspace");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-o", Open, context),
            KeyBinding::new("cmd-n", NewFile, context),
            KeyBinding::new("alt-n", crate::agents::NewSession, context),
            KeyBinding::new("cmd-w", CloseTab, context),
            KeyBinding::new("cmd-shift-w", CloseWindow, context),
            KeyBinding::new("cmd-q", Quit, context),
            // macOS sends cmd-shift-] as cmd-}: shift is already accounted for in the character.
            KeyBinding::new("cmd-}", NextTab, context),
            KeyBinding::new("cmd-{", PrevTab, context),
            KeyBinding::new("cmd-shift-]", NextTab, context),
            KeyBinding::new("cmd-shift-[", PrevTab, context),
            KeyBinding::new("ctrl-tab", NextTab, context),
            KeyBinding::new("ctrl-shift-tab", PrevTab, context),
            KeyBinding::new("ctrl-9", LastTab, context),
            // When focus is outside the editor (file tree, search fields), the active document is
            // saved.
            KeyBinding::new("cmd-s", editor::Save, context),
        ],
    );
    // The title bar's menu on Windows (part 10.9): Alt+\, as the main menu of a Windows IDE.
    // These keys are Windows' already; macOS has its menu bar (and Option-\ types «).
    if KeyOs::current() == KeyOs::Windows {
        cx.bind_keys([KeyBinding::new("alt-\\", ShowMainMenu, context)]);
    }
    // cmd-1 belongs to the file tree (as in JetBrains IDEs), so tabs by number are on ctrl.
    crate::base::keymap::bind_keys(
        cx,
        (1..=8).map(|n| KeyBinding::new(&format!("ctrl-{n}"), ActivateTab(n - 1), context)),
    );
}

impl Workspace {
    /// A window for the project `root` with the files from the command line (read in the
    /// background). Without files, the start screen is shown.
    pub fn new(
        root: Option<PathBuf>,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        // The window's red button: the same as cmd-shift-w.
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.request_close_window(window, cx))
                .unwrap_or(true)
        });
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle);
        let find_bar = cx.new(|cx| FindBar::new(window, cx));
        let project_search = cx.new(|cx| ProjectSearch::new(root.clone(), window, cx));
        let lsp = Self::build_lsp(root.clone(), cx);
        let (git, git_subscription) = Self::build_git(root.clone(), window, cx);
        let left_width = ui::LeftIslandWidth::new();
        let file_tree = root.clone().map(|root| {
            let tree = Self::build_tree(root, left_width.clone(), window, cx);
            tree.panel
                .update(cx, |panel, cx| panel.set_git(git.clone(), cx));
            tree
        });
        let bottom_height = ui::BottomIslandHeight::new();
        let terminal_panel =
            cx.new(|cx| TerminalPanel::new(root.clone(), bottom_height.clone(), window, cx));
        let problems = Self::build_problems(root.clone(), &lsp, &bottom_height, window, cx);
        let notification_center = cx.new(NotificationCenter::new);
        // The width of the right island: its tool windows share one cell (`ui::RightIslandWidth`).
        let right_width = ui::RightIslandWidth::new();
        let notifications_panel = cx.new(|cx| NotificationsPanel::new(&notification_center, cx));
        let claude = cx.new(|cx| AgentStore::new(root.clone(), cx));
        let claude_console = cx.new(|cx| AgentConsole::new(claude.clone(), window, cx));
        let plugins = cx.new(|cx| PluginStore::new(root.clone(), right_width.clone(), cx));
        plugins.update(cx, |store, cx| {
            store.set_notification_center(notification_center.downgrade());
            store.set_window_parts(git.clone(), lsp.clone(), cx);
        });
        // The plugins' tools for Claude join the window's sessions (API 0.5).
        Self::wire_plugins(&plugins, &claude, file_tree.as_ref(), cx);
        // A theme that follows macOS changes with it (Settings → Appearance → Sync with OS).
        crate::base::theme::system_appearance_changed(cx);
        plugin_updates::check_on_start(cx);
        let mut subscriptions = Self::window_subscriptions(window, cx);
        subscriptions.push(library::observe(cx));
        subscriptions.extend(Self::search_subscriptions(
            &find_bar,
            &project_search,
            window,
            cx,
        ));
        subscriptions.extend(Self::terminal_subscriptions(&terminal_panel, window, cx));
        subscriptions.extend(Self::right_island_subscriptions(
            &notification_center,
            &notifications_panel,
            &plugins,
            window,
            cx,
        ));
        subscriptions.extend(Self::claude_subscriptions(
            &claude,
            &claude_console,
            window,
            cx,
        ));
        subscriptions.extend(Self::watch_flows(cx));
        let recent = recent_projects(root.as_deref(), cx);
        let run = Self::build_run(root.clone(), &bottom_height, window, cx);
        let mut workspace = Self {
            debug: Self::build_debug(root.clone(), &run.panel, &bottom_height, window, cx),
            run,
            root,
            tabs: Vec::new(),
            active: 0,
            areas: TabAreas::default(),
            focus_handle,
            tab_strip: AreaViews::new(),
            fade_in: None,
            closing: false,
            loading: 0,
            notice: None,
            status_message: None,
            status_message_task: None,
            tab_drop: None,
            title: String::new(),
            edited: false,
            modal: None,
            leaving_modal: None,
            over: None,
            leaving_over: None,
            navigation: Default::default(),
            find_bar,
            project_search,
            file_tree,
            left: LeftIsland::new(),
            revealed: None,
            git,
            _git_subscription: git_subscription,
            last_left: None,
            strips: Default::default(),
            left_width,
            left_resizing: false,
            commit_panel: None,
            left_in_sight: None,
            recent,
            lsp,
            terminal_panel,
            terminal_open: false,
            bottom_height,
            git_window: None,
            git_open: false,
            problems,
            problems_open: false,
            notification_center,
            right_tool: None,
            right_width,
            left_glide: IslandGlide::new(),
            bottom_glide: IslandGlide::new(),
            right_glide: IslandGlide::new(),
            // The first frame takes the count as it is, without a bump.
            bell: Default::default(),
            notifications_panel,
            journal_open: false,
            plugins,
            flows_open: false,
            home: Home::default(),
            flows_transition: None,
            flows_view: None,
            claude,
            claude_console,
            library: Default::default(),
            live_board: None,
            board_epoch: 0,
            board_answers: Default::default(),
            board_pending_points: Default::default(),
            claude_last_chat: None,
            claude_chat_subscriptions: Vec::new(),
            claude_pending_mention: None,
            claude_keep_console_focus: false,
            claude_return: None,
            claude_last_editor: None,
            claude_attention: HashMap::new(),
            tab_menu: None,
            window_bounds: Some(window.window_bounds()),
            layout: None,
            saved_state: None,
            state_save: None,
            restoring: false,
            _subscriptions: subscriptions,
        };
        // Restore the project's saved state (part 10.1), then open command-line files.
        workspace.restore_initial(paths, window, cx);
        workspace
    }

    fn restore_initial(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reload_run_configs(cx);
        let state = self.root.as_deref().and_then(project_state::load);
        self.restore_state(state, paths, Source::CommandLine, window, cx);
        cx.defer(|cx| remember_open_projects(None, cx));
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    fn wire_plugins(
        plugins: &Entity<PluginStore>,
        claude: &Entity<AgentStore>,
        file_tree: Option<&TreePanel>,
        cx: &mut Context<Self>,
    ) {
        claude.update(cx, |s, _| s.set_plugins(tools::window_host(plugins)));
        if let Some(tree) = file_tree {
            tree.panel
                .update(cx, |panel, _| panel.set_plugins(plugins.clone()));
        }
    }

    /// Recent projects, most recent first, as the file has them now: another window may have
    /// opened one since this window read the list (the project popup, part 10.4).
    pub(crate) fn recent_projects(&mut self) -> &[PathBuf] {
        if let Some(list) = recent::stored() {
            self.recent = list;
        }
        &self.recent
    }

    /// Forgets a recent project (the popup's "Remove from Recent Projects"): the start screen
    /// drops it too.
    pub(crate) fn forget_recent(&mut self, root: &Path, cx: &mut Context<Self>) {
        let list = recent::remove(root);
        match recent::stored() {
            Some(_) => self.recent = list,
            None => self.recent.retain(|known| known != root),
        }
        cx.notify();
    }

    /// A new project root (cmd-o with a directory).
    fn set_root(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let root = flux_platform::path_style::canonicalize(&root).unwrap_or(root);
        self.leave_home(window, cx);
        self.claude
            .update(cx, |store, cx| store.set_root(Some(root.clone()), cx));
        self.project_search
            .update(cx, |search, cx| search.set_root(Some(root.clone()), cx));
        let (git, git_subscription) = Self::build_git(Some(root.clone()), window, cx);
        self.git = git;
        self._git_subscription = git_subscription;
        self.commit_panel = None;
        self.left.forget_project();
        // The Git window and its tabs in the editor area belong to the old hub.
        self.git_window = None;
        self.git_open = false;
        while let Some(index) = self.tabs.iter().position(|tab| tab.item.log().is_some()) {
            self.remove_tab_at(index, window, cx);
        }
        let tree = Self::build_tree(root.clone(), self.left_width.clone(), window, cx);
        tree.panel.update(cx, |panel, cx| {
            panel.set_git(self.git.clone(), cx);
            panel.set_plugins(self.plugins.clone());
        });
        self.file_tree = Some(tree);
        self.left.set_tree(true);
        self.revealed = None;
        self.recent = record_recent(&root, cx);
        self.show_message(trf("Project: {0}", &[&tilde(&root)]).into(), cx);
        self.root = Some(root.clone());
        self.terminal_panel
            .update(cx, |panel, _| panel.set_root(Some(root.clone())));
        if let Some(flows) = &self.flows_view {
            flows.update(cx, |view, _| view.set_project_root(Some(root.clone())));
        }
        self.lsp = Self::build_lsp(Some(root.clone()), cx);
        // The plugins hear the new hubs: `git-changed`, `diagnostics-changed`, their problems.
        let (git, lsp) = (self.git.clone(), self.lsp.clone());
        self.plugins.update(cx, |store, cx| {
            store.set_window_parts(git, lsp, cx);
            store.set_root(Some(root), cx);
        });
        for editor in self.editors(cx) {
            self.lsp.update(cx, |store, cx| store.register(&editor, cx));
            self.git.update(cx, |store, cx| store.register(&editor, cx));
        }
        self.reset_problems(cx);
        self.reset_runs(cx);
        self.reset_debug(cx);
        self.reveal_active(cx);
        cx.notify();
    }

    /// Language servers for a project root; the status bar follows their status, notifications
    /// tell what happened to them.
    fn build_lsp(root: Option<PathBuf>, cx: &mut Context<Self>) -> Entity<LspStore> {
        let lsp = cx.new(|cx| LspStore::new(root, cx));
        cx.observe(&lsp, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&lsp, |this, _, event, cx| match event {
            crate::editor::lsp::LspEvent::Notify(notification) => {
                this.on_server_notice(notification.clone(), cx)
            }
            // A project problem of a server is over (part 10.5): its card goes.
            crate::editor::lsp::LspEvent::Resolved { server } => {
                this.notification_center.update(cx, |center, cx| {
                    center.expire_where(
                        |card| crate::editor::lsp::status::is_problem_of(card, server),
                        cx,
                    )
                })
            }
            crate::editor::lsp::LspEvent::ApplyEdit { server, request } => {
                lsp_edits::apply_server_edit(this, server.clone(), request.clone(), cx)
            }
        })
        .detach();
        cx.subscribe(&lsp, |this, _, event: &DiagnosticsChanged, cx| {
            this.closed_files_checked(&event.0, cx)
        })
        .detach();
        lsp
    }

    /// Git of a project root; its hints go to the status bar, what happened — to notifications.
    fn build_git(
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<GitStore>, Subscription) {
        let git = cx.new(|cx| GitStore::new(root, cx));
        cx.observe(&git, |this, git, cx| {
            // A card that offers the next step of a merge or a rebase ("Resolve…", "Continue
            // Rebase", "Abort") is stale once nothing is in progress and nothing conflicts.
            let idle = {
                let git = git.read(cx);
                git.repos_in_progress().is_empty() && git.conflicts().is_empty()
            };
            if idle {
                this.notification_center.update(cx, |center, cx| {
                    center.expire_where(|card| card.offers(OPERATION_ACTIONS), cx)
                });
            }
            cx.notify()
        })
        .detach();
        let subscription = cx.subscribe_in(&git, window, |this, _, event, window, cx| {
            this.on_git_event(event, window, cx)
        });
        (git, subscription)
    }

    pub(crate) fn git(&self) -> &Entity<GitStore> {
        &self.git
    }

    fn on_git_event(&mut self, event: &GitEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            GitEvent::Message(message) => self.show_message(message.clone(), cx),
            GitEvent::Notify(notification) => self.notify(notification.clone(), cx),
            GitEvent::WorkTreeChanged(repo) => self.work_tree_changed(*repo, window, cx),
            GitEvent::ShowConflicts => self.show_conflicts_dialog(None, window, cx),
        }
    }

    /// Closes the notifications that offer one of the actions named (the user did it another way).
    pub(crate) fn dismiss_notifications(&mut self, actions: &[&str], cx: &mut Context<Self>) {
        self.notification_center.update(cx, |center, cx| {
            center.expire_where(|card| card.offers(actions), cx)
        });
    }

    /// Closes the notifications `stale` picks (what they told is over).
    pub(crate) fn dismiss_notifications_where(
        &mut self,
        stale: impl Fn(&crate::base::notifications::Notification) -> bool,
        cx: &mut Context<Self>,
    ) {
        self.notification_center
            .update(cx, |center, cx| center.expire_where(stale, cx));
    }

    /// A notification: to the journal and, as its group's display says, a card in the corner.
    pub(crate) fn notify(
        &mut self,
        notification: crate::base::notifications::Notification,
        cx: &mut Context<Self>,
    ) {
        self.notification_center
            .update(cx, |center, cx| center.notify(notification, cx));
    }

    /// A git operation changed files of a repository (checkout, merge, stash…): open documents
    /// take what is on disk now; unmodified ones whose files are gone close (a modified one stays,
    /// saving brings the file back).
    fn work_tree_changed(&mut self, repo: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_documents(None, cx);
        let Some(work_dir) = self
            .git
            .read(cx)
            .repos()
            .get(repo)
            .map(|entry| entry.repo.work_dir.clone())
        else {
            return;
        };
        let gone: Vec<PathBuf> = self
            .editors(cx)
            .iter()
            .filter_map(|editor| editor.read(cx).document().path().map(Path::to_path_buf))
            .filter(|path| path.starts_with(&work_dir) && !path.exists())
            .collect();
        if !gone.is_empty() {
            self.documents_removed(&gone, window, cx);
        }
    }

    /// A message to the user: in the active editor's status bar; under a terminal tab, in the
    /// window's status bar for a few seconds; in an empty window, under the hint.
    pub(crate) fn show_message(&mut self, message: SharedString, cx: &mut Context<Self>) {
        let editor = match self.active_item() {
            Some(TabItem::Diff(view)) => view.read(cx).working_copy().cloned(),
            _ => None,
        };
        if let Some(editor) = editor {
            return editor.update(cx, |editor, cx| editor.show_status(message, cx));
        }
        match self.active_item() {
            Some(TabItem::Editor(editor)) => {
                editor.update(cx, |editor, cx| editor.show_status(message, cx))
            }
            Some(
                TabItem::Terminal(_)
                | TabItem::Diff(_)
                | TabItem::Log(_)
                | TabItem::Agent(_)
                | TabItem::Image(_)
                | TabItem::Plugin(..),
            ) => {
                self.status_message = Some(message);
                self.status_message_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(STATUS_MESSAGE_DURATION)
                        .await;
                    this.update(cx, |this, cx| {
                        this.status_message = None;
                        cx.notify();
                    })
                    .ok();
                }));
                cx.notify();
            }
            None => {
                self.notice = Some(message);
                cx.notify();
            }
        }
    }

    /// cmd-f / cmd-alt-f: the find bar for the active tab. A terminal tab searches its output
    /// itself (the terminal handles cmd-f when it has focus): focus goes there with the request —
    /// unless it came from there, unhandled.
    fn deploy_find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(group) = self.active_terminal() {
            if !contains_focus(&group, window, cx) {
                window.focus(&group.focus_handle(cx));
                window.dispatch_action(find_bar::Deploy.boxed_clone(), cx);
            }
            return;
        }
        let editor = self.active_editor();
        self.find_bar
            .update(cx, |bar, cx| bar.deploy(replace, editor, window, cx));
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_title(window, cx);
        self.sync_live_board(window, cx);
        if window.is_window_active() {
            self.sample_usage(window, cx);
        }
        // The tabs or the islands changed since the last frame: the project's state is saved soon.
        let layout = self.layout_key();
        if self.layout.as_ref() != Some(&layout) {
            self.layout = Some(layout);
            self.schedule_state_save(cx);
        }
        self.sync_left_in_sight(cx);
        let ui = Theme::ui(cx);
        // The session actions of Claude are offered while a chat is current.
        let claude_chat = self.current_claude_chat(window, cx).is_some();
        let root = div()
            .key_context("Workspace")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(ui.frame)
            .text_color(ui.foreground)
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD));
        let root = self.register_actions(root, claude_chat, cx);
        let root = self.run_actions(root, cx);
        let root = run_gutter::run_gutter_actions(run_panel::run_panel_actions(root, cx), cx);
        let root = debug_panel::debug_actions(root, cx);
        if self.tab_drop.is_some() && !cx.has_active_drag() {
            self.tab_drop = None;
        }
        // The look of the window (part 10.4), as `IslandLook` has it.
        let look = IslandLook::new(ui, cx);
        // The start page over the whole window, or the window's frame with what is open in it. On
        // top: the cards, the journal, project search and overlay windows.
        let page = if self.home_shown() {
            self.render_home(window, cx).into_any_element()
        } else {
            self.render_frame(look, window, cx).into_any_element()
        };
        // The cards in the corner, unless the journal is in sight (then they go there).
        let workspace = cx.weak_entity();
        let cards = (!self.journal_open)
            .then(|| notifications::overlay(self.notification_center.read(cx).cards(), cx))
            .flatten();
        // Prepaint has collected the actual hitboxes, including deferred menus.
        let route = gpui::canvas(
            |_, _, _| (),
            move |_, _, win, cx| {
                let _ = workspace.read_with(cx, |ws, _| ws.route_page_input(win));
            },
        )
        .absolute()
        .inset_0();
        // The settings window covers their corner, and what is done in it is told by them.
        let (cards, over_settings) = match crate::frame::settings_view::is_open(self) {
            true => (None, cards),
            false => (cards, None),
        };
        let journal = self.render_journal(ui, cx);
        root.child(page)
            .child(route)
            .children(cards)
            .children(journal)
            .children(self.render_project_search(cx))
            .children(self.render_modal(window, cx))
            .children(over_settings)
            .child(crate::base::context_menu::ContextMenu::slot(
                "tab-menu",
                self.tab_menu
                    .as_ref()
                    .map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

// --- Miscellaneous ---

/// Whether focus is in one of the terminal tab's terminals.
fn contains_focus(group: &Entity<TerminalGroup>, window: &Window, cx: &App) -> bool {
    group
        .read(cx)
        .views()
        .iter()
        .any(|view| view.focus_handle(cx).contains_focused(window, cx))
}

/// Restores focus to where it was (if it was remembered).
fn restore_focus(focus: Option<FocusHandle>, window: &mut Window) {
    if let Some(focus) = focus {
        window.focus(&focus);
    }
}

fn is_modified(editor: &Entity<Editor>, cx: &App) -> bool {
    editor.read(cx).document().is_modified()
}

/// The working copy a diff opened without a tab of its own.
fn owned_editor(view: &Entity<DiffView>, cx: &App) -> Option<Entity<Editor>> {
    let view = view.read(cx);
    view.working().filter(|_| view.owns_working()).cloned()
}

/// Reads a file (on a background thread). A directory is not opened as a file: it can only be a
/// project root.
fn read_document(path: PathBuf) -> Result<Document, OpenError> {
    // The real path: the same file opened as `/tmp/x` and `/private/tmp/x` is one tab, and git (whose
    // working trees are canonical) recognizes it.
    let path = canonical(&path);
    if path.is_dir() {
        let reason = "This is a folder.".into();
        return Err(OpenError {
            path,
            reason,
            binary: false,
        });
    }
    Document::open(&path).map_err(|err| OpenError {
        path,
        reason: match err.kind() {
            io::ErrorKind::InvalidData => "The file isn’t text.".into(),
            io::ErrorKind::PermissionDenied => "You have no rights to read the file.".into(),
            _ => err.to_string(),
        },
        binary: err.kind() == io::ErrorKind::InvalidData,
    })
}

/// Path for the "is this the same file" comparison: canonical, or, for a file that does not exist
/// yet, the canonical directory plus the name.
fn canonical(path: &Path) -> PathBuf {
    if let Ok(path) = flux_platform::path_style::canonicalize(path) {
        return path;
    }
    match (
        path.parent()
            .and_then(|dir| flux_platform::path_style::canonicalize(dir).ok()),
        path.file_name(),
    ) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}

/// The name of a document in the interface: its file name, «untitled» before it is saved.
fn document_name(document: &Document) -> String {
    match document.path() {
        Some(_) => document.display_name(),
        None => tr("untitled").to_string(),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_window_quits_on_windows_only() {
        // Windows: an app ends with its last window, through Exit's questions (part 10.9); macOS
        // closes it as any other window.
        assert!(last_window_quits(KeyOs::Windows));
        assert!(!last_window_quits(KeyOs::Mac));
    }
}

mod bindings;
mod popup_origins;
pub(crate) mod settings_file;

pub(crate) use crate::base::ui_scale::TRAFFIC_LIGHTS_WIDTH;

pub(crate) use bindings::{
    init_agent_hub_host, init_contributions, init_flow_workspace_host, init_guard, init_zoom,
};
