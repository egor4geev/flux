//! Root view of the window: the file tree, tabs with documents and terminals, the terminal panel,
//! opening files, closing tabs and the window, and quitting, with prompts about unsaved changes and
//! running commands.

mod actions;
mod bottom_island;
mod chat_console;
mod chat_mentions;
mod chat_tabs;
mod chats;
mod chrome;
mod close;
mod git_tabs;
mod islands;
mod left_island;
mod main_island;
mod modals;
mod open;
mod plugin_islands;
mod state;
mod sync;
mod tab_bar;
mod tab_face;
mod tabs;
mod windows;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_core::Document;
use gpui::{
    Action, App, Context, Entity, EntityId, FocusHandle, Focusable, KeyBinding, Render,
    ScrollHandle, SharedString, Subscription, Task, WeakEntity, Window, WindowBounds, actions, div,
    prelude::*, px,
};

use crate::agents::ClaudeStore;
use crate::agents::chat::ClaudeChat;
use crate::agents::console::ClaudeConsole;
use crate::base::find_bar::{self, FindBar};
use crate::base::keymap::KeyOs;
use crate::base::notification_center::NotificationCenter;
use crate::base::notifications;
use crate::base::theme::{self, Theme};
use crate::base::ui;
use crate::editor::diff_view::DiffView;
use crate::editor::lsp::LspStore;
use crate::editor::{self, Editor};
use crate::frame::launchpad;
use crate::frame::notifications_panel::NotificationsPanel;
use crate::git::{GitEvent, GitStore};
use crate::i18n::{tr, trf};
use crate::plugins::{PluginStore, ToolKey, updates};
use crate::project::recent;
use crate::project::state::{self as project_state, ProjectState};
use crate::search::project_search::ProjectSearch;
use crate::terminal::group::TerminalGroup;
use crate::terminal::panel::TerminalPanel;

use bottom_island::GitWindowHandle;
use close::Processes;
use git_tabs::CommitPanelHandle;
use islands::{BottomTool, IslandGlide, IslandLook, LeftTool, RightTool};
use left_island::{LeftIsland, TreePanel};
use modals::Modal;
#[cfg(doc)]
pub(crate) use modals::ModalKind;
use open::{OpenError, Source};
use state::LayoutKey;
pub(crate) use tab_bar::DraggedEditorTab;
use tab_face::{
    TAB_HEIGHT, close_button, insertion_index, label, moved_index, status_text, tab_details,
    tab_face, tab_shell, terminal_details,
};
use tabs::{Tab, TabItem, TabMenu};
use windows::{
    last_window_quits, other_project_windows, quit, quit_requested, record_recent, save_windows,
    start_quit,
};
pub(crate) use windows::{
    open_project_window, open_project_window_in_background, open_startup_windows, open_window,
    project_window, quit_to_update, remember_open_projects,
};

/// Space for the macOS traffic lights in the title bar (the buttons are placed by `open_window` via
/// `traffic_light_position`, and anew at another interface scale — `crate::base::ui_scale::traffic_lights`).
pub(crate) const TRAFFIC_LIGHTS_WIDTH: f32 = 84.;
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
        NextTab,
        PrevTab,
        LastTab,
        /// Windows: the title bar's menu (`Alt+\`), the menu bar's menus (part 10.9).
        ShowMainMenu,
    ]
);

/// Go to the tab with the given number (zero-based): ctrl-1…ctrl-8.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = workspace, no_json)]
pub struct ActivateTab(pub usize);

/// Make the directory the window's project root (a recent project on the start screen).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = workspace, no_json)]
pub struct OpenProject(pub PathBuf);

pub fn init(cx: &mut App) {
    bind_keys(cx);
    cx.on_action(quit);
    // Quit in the Dock or its menu, logging out, restarting, shutting down (part 10.5): macOS waits
    // while the windows ask about their unsaved documents, as for ⌘Q (Flux's patch of gpui).
    cx.on_quit_requested(quit_requested);
    // Quitting (⌘Q, Quit in the Dock, logging out): every window saves its project's state, and the
    // open project windows are remembered for the next launch.
    cx.on_app_quit(|cx| {
        save_windows(cx);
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

/// A location in a file to jump to: a zero-based line and columns in characters; `start..end` is
/// selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

/// Root view of the window: the tabs (one editor per document, terminal tabs moved from the panel)
/// and the active one among them, the search panels, the terminal panel, the overlay windows.
pub struct Workspace {
    /// Project root: files (cmd-p) and text (cmd-shift-f) are searched within it.
    root: Option<PathBuf>,
    tabs: Vec<Tab>,
    active: usize,
    /// Focus handle of the empty window: without it, cmd-o, cmd-n, cmd-w, and cmd-q would not work.
    focus_handle: FocusHandle,
    tab_scroll: ScrollHandle,
    /// The start screen was in the last drawn frame (see `render_start`).
    start_drawn: bool,
    /// Unsaved documents are being reviewed: new close requests are ignored.
    closing: bool,
    /// How many batches of files are still being read in the background.
    loading: usize,
    /// Message in the empty window; when tabs are open, messages go to the editor's status bar.
    notice: Option<SharedString>,
    /// A status bar message while a terminal tab is active; it goes away after a few seconds.
    status_message: Option<SharedString>,
    status_message_task: Option<Task<()>>,
    /// Where a tab dragged over the tab strip would land: the strip shows a marker there.
    tab_drop: Option<usize>,
    /// The window title and the "has unsaved changes" flag as last set.
    title: String,
    edited: bool,
    /// Overlay window above the tabs: command palette, file search.
    modal: Option<Modal>,
    /// The overlay window that just closed, fading out without input (`crate::base::motion`).
    leaving_modal: Option<crate::base::motion::Leaving<Modal>>,
    /// A plugin's form or text question over Settings (a sign-in from the plugin's page), the
    /// media viewer over a dialog (a plugin's profile gallery, FluxGram part 5): the one overlay
    /// window allowed above another, with a backdrop of its own; closing it gives what is under it
    /// the focus back.
    over: Option<Modal>,
    /// [`Self::over`] that just closed, fading out.
    leaving_over: Option<crate::base::motion::Leaving<Modal>>,
    /// Back / Forward along go-to-definition jumps, and the language server request in flight.
    pub(crate) navigation: crate::editor::navigation::NavState,
    /// The in-document find bar (between the tabs and the text).
    find_bar: Entity<FindBar>,
    /// Project search panel (below the text).
    project_search: Entity<ProjectSearch>,
    /// The file tree on the left; present only when there is a project root.
    file_tree: Option<TreePanel>,
    /// What the left island shows — the tree, the commit window, the Claude console, a plugin's
    /// window — and what comes back when the one on top goes.
    left: LeftIsland,
    /// The file last shown in the tree: the tree follows the active tab.
    revealed: Option<PathBuf>,
    /// Git of the project: repositories, changes, the branch in the title bar; recreated with the
    /// root.
    git: Entity<GitStore>,
    _git_subscription: Subscription,
    /// The width shared by the tools in the left island.
    left_width: ui::LeftIslandWidth,
    left_resizing: bool,
    /// The commit window: in the left island instead of the tree (⌘0, ⌘K); made when first shown.
    commit_panel: Option<CommitPanelHandle>,
    /// The plugin's window of the left island its plugin was last told is shown.
    left_in_sight: Option<ToolKey>,
    /// Recent projects for the start screen, most recent first.
    recent: Vec<PathBuf>,
    /// Language servers of the project; recreated with the root.
    pub(crate) lsp: Entity<LspStore>,
    /// Terminals: an island under the editor (⌥F12).
    terminal_panel: Entity<TerminalPanel>,
    terminal_open: bool,
    /// The island under the editor shows the terminals or the Git window; they share its height.
    bottom_height: ui::BottomIslandHeight,
    /// The Git window (⌘9): the log and histories; made when first shown, recreated with the git
    /// hub.
    git_window: Option<GitWindowHandle>,
    git_open: bool,
    /// The notification center: the journal (the Notifications window) and the cards in the bottom
    /// right corner.
    notification_center: Entity<NotificationCenter>,
    /// The island on the right: the tool window shown in it, if any.
    right_tool: Option<RightTool>,
    /// The width of the island on the right, shared by its tool windows.
    right_width: ui::RightIslandWidth,
    /// The islands of tool windows gliding open and closed (`crate::base::motion`).
    left_glide: IslandGlide<LeftTool>,
    bottom_glide: IslandGlide<BottomTool>,
    right_glide: IslandGlide<RightTool>,
    /// The tab strip's motion (`crate::base::tab_strip`): the highlight gliding to the active tab, tabs
    /// gliding into place, closed ones fading out.
    tab_strip: crate::base::tab_strip::TabStrip,
    /// The editor area fades in: the window took another project ("This Window"), or the first
    /// tab replaced the start screen. Since when.
    fade_in: Option<Instant>,
    /// The bell's unread count as last drawn, and when it last grew (the badge bumps).
    bell: std::cell::Cell<crate::base::badge::Bump>,
    /// The Notifications window (the journal of the notification center).
    notifications_panel: Entity<NotificationsPanel>,
    /// The journal of notifications floats over the window ([`Self::open_journal`]).
    journal_open: bool,
    /// The window's plugins: their commands, tool windows (in the island on the right), status
    /// bar items; they learn what happens in the window.
    pub(crate) plugins: Entity<PluginStore>,
    /// Full-content Automations workspace mode (ADR-045 Part 2, ⇧⌘2); not persisted in project layout.
    flows_open: bool,
    flows_transition: Option<(Instant, f32)>,
    /// Per-window Automations UI observing global `FlowsModel` (created lazily on first open).
    flows_view: Option<Entity<crate::flows::view::FlowsView>>,
    /// Claude Code: the window's sessions (stage 9).
    pub(crate) claude: Entity<ClaudeStore>,
    /// The Claude console: the sessions of the project, in the left island.
    claude_console: Entity<ClaudeConsole>,
    /// The chat whose tab was last active: ⌘Esc from the console goes back to it.
    claude_last_chat: Option<WeakEntity<ClaudeChat>>,
    /// The chats' events, by chat (a chat goes with its session).
    claude_chat_subscriptions: Vec<(Entity<ClaudeChat>, Subscription)>,
    /// ⌥⌘K without a chat: the mention waits for the session being started.
    claude_pending_mention: Option<String>,
    /// A session resumed by a click in the console: its tab shows, the keyboard stays in the
    /// console.
    claude_keep_console_focus: bool,
    /// The tab that was active before ⌘Esc went to a chat tab: ⌘Esc there goes back to it.
    claude_return: Option<TabItem>,
    /// The document last active in the editor: the chats mention its file and selection.
    claude_last_editor: Option<WeakEntity<Editor>>,
    /// The cards that ask the user about a session's question, by session and the CLI's request:
    /// they expire once it is answered.
    claude_attention: HashMap<(EntityId, String), crate::base::notification_center::NotificationId>,
    /// The context menu of an editor tab (the right button).
    tab_menu: Option<TabMenu>,
    /// The window's frame as it last changed: saved with the project's state.
    window_bounds: Option<WindowBounds>,
    /// What the project's state depends on besides the carets, as last drawn: when it changes, a
    /// save is scheduled.
    layout: Option<LayoutKey>,
    /// The project's state as last saved (part 10.1): an unchanged one isn't written again.
    saved_state: Option<ProjectState>,
    /// Saves the state a moment after the tabs or the layout changed.
    state_save: Option<Task<()>>,
    /// The saved tabs are being read back: until they are in, nothing is saved (the half-restored
    /// window would be saved over the whole one).
    restoring: bool,
    _subscriptions: Vec<Subscription>,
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
        let notification_center = cx.new(NotificationCenter::new);
        // The width of the right island: its tool windows share one cell (`ui::RightIslandWidth`).
        let right_width = ui::RightIslandWidth::new();
        let notifications_panel = cx.new(|cx| {
            NotificationsPanel::new(notification_center.clone(), right_width.clone(), cx)
        });
        let claude = cx.new(|cx| ClaudeStore::new(root.clone(), cx));
        let claude_console = cx.new(|cx| ClaudeConsole::new(claude.clone(), window, cx));
        let plugins = cx.new(|cx| PluginStore::new(root.clone(), right_width.clone(), cx));
        plugins.update(cx, |store, cx| {
            store.set_notification_center(notification_center.downgrade());
            store.set_window_parts(git.clone(), lsp.clone(), cx);
        });
        // The plugins' tools for Claude join the window's sessions (API 0.5).
        claude.update(cx, |store, _| store.set_plugins(plugins.downgrade()));
        if let Some(tree) = &file_tree {
            tree.panel
                .update(cx, |panel, _| panel.set_plugins(plugins.clone()));
        }
        // The panels open and close on their own (Esc, ×); when they do, the window layout changes
        // too.
        // A theme that follows macOS changes with it (Settings → Appearance → Sync with OS).
        crate::base::theme::system_appearance_changed(cx);
        // Updates of the installed plugins, once the plugins are found (stage 8.3).
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, updates::check_on_start).ok();
        });
        let mut subscriptions = Self::window_subscriptions(window, cx);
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
        if let Some(flows) = crate::flows::service::global(cx) {
            subscriptions.push(cx.observe(&flows, |_, _, cx| cx.notify()));
        }
        let recent = match &root {
            Some(root) => record_recent(root, cx),
            None => recent::load(),
        };
        let tab_scroll = ScrollHandle::new();
        let mut workspace = Self {
            root,
            tabs: Vec::new(),
            active: 0,
            focus_handle,
            tab_strip: crate::base::tab_strip::TabStrip::new(tab_scroll.clone()),
            fade_in: None,
            tab_scroll,
            start_drawn: false,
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
            flows_transition: None,
            flows_view: None,
            claude,
            claude_console,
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
        // The project comes back as it was left (part 10.1); the files from the command line open
        // after its documents.
        let state = workspace.root.as_deref().and_then(project_state::load);
        workspace.restore_state(state, paths, Source::CommandLine, window, cx);
        cx.defer(|cx| remember_open_projects(None, cx));
        workspace
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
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
                this.notify(notification.clone(), cx)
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
                crate::editor::code_actions::apply_server_edit(
                    this,
                    server.clone(),
                    request.clone(),
                    cx,
                )
            }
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
            .filter_map(|editor| editor.read(cx).document.path().map(Path::to_path_buf))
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
                | TabItem::Merge(_)
                | TabItem::Log(_)
                | TabItem::Claude(_)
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
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD));
        let root = self.register_actions(root, claude_chat, cx);
        // The window frame: the title bar, the launchpad and the islands (the tree on the left; on
        // the right, the tabs, the find bar, and the text, a terminal tab, or the start screen; under
        // them, the terminal panel), the status bar. On top: project search and overlay windows.
        if self.tab_drop.is_some() && !cx.has_active_drag() {
            self.tab_drop = None;
        }
        // The look of the window (part 10.4), as `IslandLook` has it.
        let look = IslandLook::new(ui, cx);
        let IslandLook {
            flat, gap, line, ..
        } = look;
        let main = self.render_main_island(look, window, cx);
        // The islands of tool windows glide open and closed (`IslandGlide`, `island_slot`); their
        // sizes across the window are their tools' and their borders.
        let tree = self.render_left_island(look, window, cx);
        let bottom = self.render_bottom_island(look, window, cx);
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(main)
            .children(bottom);
        let right = self.render_right_island(look, window, cx);
        // The cards in the corner, unless the journal is in sight (then they go there).
        let cards = (!self.journal_open)
            .then(|| notifications::overlay(self.notification_center.read(cx).cards(), cx))
            .flatten();
        let journal = self.render_journal(look, cx);
        let (workspace_islands, flows_island) = self.render_layers(tree, main, right, look, window);
        // On the left, the launchpad (the tool strip) on the frame, followed by the islands. Flat:
        // no glow, and lines under the title bar and over the status bar.
        root.when(!flat, |root| root.child(ui::frame_glow(ui)))
            .child(self.render_title_bar(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .pl(px(if flat { 0. } else { 2. }))
                    .pr(px(gap))
                    .flex()
                    .flex_row()
                    .gap(px(gap))
                    .when(flat, |row| row.border_y_1().border_color(line))
                    .child(launchpad::render(self, cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .children(workspace_islands)
                            .children(flows_island),
                    ),
            )
            .child(self.render_status_row(window, cx))
            .children(cards)
            .children(journal)
            .children(self.render_project_search(cx))
            .children(self.render_modal(window, cx))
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
    editor.read(cx).document.is_modified()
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
        let reason = "is a directory".into();
        return Err(OpenError { path, reason });
    }
    Document::open(&path).map_err(|err| OpenError {
        path,
        reason: err.to_string(),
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

/// Display path: the home directory is shown as `~` (on Windows `~\dev\app`).
pub(crate) fn tilde(path: &Path) -> String {
    let home = flux_platform::paths::home();
    if flux_platform::PathStyle::NATIVE == flux_platform::PathStyle::Windows {
        return match home {
            Some(home) => flux_platform::PathStyle::Windows
                .tilde(&path.to_string_lossy(), &home.to_string_lossy()),
            None => path.display().to_string(),
        };
    }
    match home
        .as_deref()
        .and_then(|home| path.strip_prefix(home).ok())
    {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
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

    #[test]
    fn home_is_shown_as_tilde() {
        let home = flux_platform::paths::home().unwrap();
        assert_eq!(tilde(&home), "~");
        assert_eq!(
            tilde(&home.join("dev").join("flux")),
            flux_platform::PathStyle::NATIVE.native("~/dev/flux")
        );
        assert_eq!(tilde(Path::new("/opt/x")), "/opt/x");
    }
}
