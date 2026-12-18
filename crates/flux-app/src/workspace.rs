//! Root view of the window: the file tree, tabs with documents and terminals, the terminal panel,
//! opening files, closing tabs and the window, and quitting, with prompts about unsaved changes and
//! running commands.

mod bottom_island;
mod close;
mod git_tabs;
mod islands;
mod left_island;
mod open;
mod plugin_islands;
mod state;
mod sync;
mod tab_bar;
mod tab_face;
mod tabs;
mod windows;

use std::collections::HashMap;
#[cfg(feature = "scenario")]
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_core::Document;
use gpui::{
    Action, AnyElement, AnyView, App, ClickEvent, Context, Corner, DismissEvent, DragMoveEvent,
    Entity, EntityId, FocusHandle, Focusable, KeyBinding, ManagedView, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, Point, Render, ScrollHandle, SharedString, StyleRefinement, Subscription,
    Task, WeakEntity, Window, WindowBounds, actions, anchored, deferred, div, point, prelude::*,
    px, relative,
};

use crate::claude::{self, ClaudeStore, ClaudeStoreEvent};
use crate::claude_chat::{ClaudeChat, ClaudeChatEvent, DraggedClaudeChat};
use crate::claude_composer::EditorContext;
use crate::claude_console::{ClaudeConsole, ClaudeConsoleEvent, SessionRef};
use crate::context_menu::ContextMenu;
use crate::dialog::Dialog;
use crate::diff_view::DiffView;
use crate::editor::{self, Editor};
use crate::file_tree;
use crate::find_bar::{self, FindBar};
use crate::git::{GitEvent, GitStore};
use crate::git_window::{self, DraggedLogTab};
use crate::i18n::{tr, trf, trn};
use crate::icons::{IconName, file_icon, icon};
use crate::image_view::{self, ImageSource};
use crate::keymap::KeyOs;
use crate::launchpad;
use crate::lsp::LspStore;
use crate::motion::TransitionExt;
use crate::notification_center::NotificationCenter;
use crate::notification_center::NotificationGroup;
use crate::notifications::{self, Notification};
use crate::notifications_panel::{self, NotificationsPanel};
use crate::plugins::{self, PluginStore, ToolKey};
use crate::project_search::{self, ProjectSearch, ProjectSearchEvent};
use crate::project_state::{self, ProjectState};
use crate::start_screen::{self, StartScreen};
use crate::terminal_group::{DraggedTerminal, TerminalGroup};
use crate::terminal_panel::{self, TerminalPanel};
use crate::theme::{self, Theme, UiColors};
use crate::title_bar;
use crate::ui::{self, GAP, RADIUS_MD, RADIUS_SM, STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT};
use crate::{command_palette, file_finder, go_to_line, recent};

use bottom_island::GitWindowHandle;
use close::Processes;
use git_tabs::CommitPanelHandle;
use islands::{BottomTool, IslandGlide, LeftTool, RightTool, Side, island_slot};
use left_island::TreePanel;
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

/// Offset of the overlay window (palette, file search) from the top of the window.
const MODAL_TOP: f32 = TITLE_BAR_HEIGHT + 32.;
/// Space for the macOS traffic lights in the title bar (the buttons are placed by `open_window` via
/// `traffic_light_position`, and anew at another interface scale — `ui_scale::traffic_lights`).
pub(crate) const TRAFFIC_LIGHTS_WIDTH: f32 = 84.;
/// Project search is an overlay window: its share of the window width, and the upper limit.
const SEARCH_WIDTH: f32 = 0.84;
const SEARCH_MAX_WIDTH: f32 = 1080.;
/// In a window narrower than this, the file search bar is not shown in the title bar: it would not
/// fit between the buttons.
const TITLE_SEARCH_MIN_WINDOW: f32 = 920.;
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
/// The bell when its unread count grows: the count bumps (`crate::badge`); the icon swings this
/// many times this far to the sides, dying down.
const BELL_SWINGS: f32 = 2.5;
const BELL_SWING: f32 = 2.5;
const BELL_WOBBLE: crate::motion::Curve =
    crate::motion::Curve::eased(Duration::from_millis(520), crate::motion::Easing::Linear);
/// A window's size when nothing else says it (the first launch, a project never opened).
const WINDOW_SIZE: (f32, f32) = (1240., 820.);
/// A new window opens this far right and down from the window it was opened from, as in macOS.
const CASCADE: f32 = 28.;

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
    crate::keymap::bind_keys(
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
    crate::keymap::bind_keys(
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
    /// The overlay window that just closed, fading out without input (`crate::motion`).
    leaving_modal: Option<crate::motion::Leaving<Modal>>,
    /// A plugin's form or text question over Settings (a sign-in from the plugin's page), the
    /// media viewer over a dialog (a plugin's profile gallery, FluxGram part 5): the one overlay
    /// window allowed above another, with a backdrop of its own; closing it gives what is under it
    /// the focus back.
    over: Option<Modal>,
    /// [`Self::over`] that just closed, fading out.
    leaving_over: Option<crate::motion::Leaving<Modal>>,
    /// Back / Forward along go-to-definition jumps, and the language server request in flight.
    pub(crate) navigation: crate::navigation::NavState,
    /// The in-document find bar (between the tabs and the text).
    find_bar: Entity<FindBar>,
    /// Project search panel (below the text).
    project_search: Entity<ProjectSearch>,
    /// The file tree on the left; present only when there is a project root.
    file_tree: Option<TreePanel>,
    /// The tree is shown (cmd-1).
    tree_open: bool,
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
    commit_open: bool,
    /// The tree was shown when the commit window took its place: hiding the commit window brings it
    /// back.
    tree_before_commit: bool,
    /// The Claude console in the left island instead of the tree or the commit window (⌘Esc, part
    /// «Пульт Claude»).
    console_open: bool,
    /// What the left island showed before the console took it (the tree, the commit window):
    /// hiding the console brings it back.
    left_before_console: (bool, bool),
    /// A plugin's window of the left island (`location = "left"`, API 0.5) in place of the tree or
    /// the commit window; the console comes over it and goes back to it.
    left_plugin: Option<ToolKey>,
    /// What the left island showed before the plugin's window took it (the tree, the commit
    /// window): hiding the window brings it back.
    left_before_plugin: (bool, bool),
    /// The plugin's window the project's state had on the left (plugin, window): shown once the
    /// plugins are found.
    pending_left: Option<(SharedString, SharedString)>,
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
    /// The islands of tool windows gliding open and closed (`crate::motion`).
    left_glide: IslandGlide<LeftTool>,
    bottom_glide: IslandGlide<BottomTool>,
    right_glide: IslandGlide<RightTool>,
    /// The tab strip's motion (`crate::tab_strip`): the highlight gliding to the active tab, tabs
    /// gliding into place, closed ones fading out.
    tab_strip: crate::tab_strip::TabStrip,
    /// The editor area fades in: the window took another project ("This Window"), or the first
    /// tab replaced the start screen. Since when.
    fade_in: Option<Instant>,
    /// The bell's unread count as last drawn, and when it last grew (the badge bumps).
    bell: std::cell::Cell<crate::badge::Bump>,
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
    flows_view: Option<Entity<crate::flows_view::FlowsView>>,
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
    claude_attention: HashMap<(EntityId, String), crate::notification_center::NotificationId>,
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

/// Overlay window. It closes by itself (`DismissEvent`: Esc, making a choice) or when the same
/// window is invoked again; focus returns to where it was before opening. How else it goes depends
/// on its [`ModalKind`].
struct Modal {
    view: AnyView,
    kind: ModalKind,
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
    /// Shown at this window point (rename, under its symbol) instead of the top center.
    anchor: Option<Point<Pixels>>,
    /// The overlay's corner at `anchor`: its top left (under a symbol) or its bottom left (above
    /// a status bar item, part 10.3).
    anchor_corner: Corner,
    _subscriptions: Vec<Subscription>,
}

/// The two kinds of overlay windows (wiki: "Design System", popups).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalKind {
    /// A light popup — a search list (palette, file search), a quick list or a menu (⌃V, branches,
    /// usages), an inline field (rename): a click outside closes it, and so does focus leaving it
    /// (for example, ⌘N opened a tab).
    Popup,
    /// A dialog with data entered or chosen (Push, New Branch, Settings): modal, as in JetBrains
    /// IDEs. The window behind it doesn't take clicks, a click outside doesn't close it, and
    /// shortcuts don't replace it with a popup; focus leaving it (a question on top of it) doesn't
    /// close it either.
    Dialog,
    /// A viewer over the whole window under the title bar, on a veil of its own: the picture popup
    /// (`image_popup`). It closes as a popup does, except that a click beside its picture is its
    /// own to handle; the title bar stays live, as under a dialog.
    Viewer,
}

/// Where the paths came from: this determines where errors are reported.
#[derive(Clone, Copy)]
enum Source {
    CommandLine,
    Dialog,
}

/// A file that could not be opened.
struct OpenError {
    path: PathBuf,
    reason: String,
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
        crate::theme::system_appearance_changed(cx);
        // Updates of the installed plugins, once the plugins are found (stage 8.3).
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, crate::plugin_updates::check_on_start).ok();
        });
        let mut subscriptions = vec![
            cx.observe_window_appearance(window, |_, _, cx| {
                crate::theme::system_appearance_changed(cx)
            }),
            // Files may have changed while the window was inactive (git in a terminal, another
            // editor): the watcher reports them, and a refresh on return makes sure.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    // Another Flux that quit may have given ⌘Esc back to macOS.
                    crate::system_shortcuts::claim();
                    this.git.update(cx, |git, cx| git.refresh(cx));
                    this.sync_documents(None, cx);
                    // The window in front is the one to come back in front after a restart.
                    cx.defer(|cx| remember_open_projects(None, cx));
                } else {
                    // The carets and the scroll aren't watched: leaving the window saves them.
                    this.save_state(cx);
                }
            }),
            cx.observe_window_bounds(window, |this, window, cx| {
                this.window_bounds = Some(window.window_bounds());
                this.schedule_state_save(cx);
            }),
            cx.observe(&find_bar, |_, _, cx| cx.notify()),
            cx.observe(&project_search, |_, _, cx| cx.notify()),
            cx.observe(&terminal_panel, |_, _, cx| cx.notify()),
            cx.observe(&notification_center, |_, _, cx| cx.notify()),
            cx.observe(&notifications_panel, |_, _, cx| cx.notify()),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
            cx.subscribe_in(&plugins, window, Self::on_plugin_store_event),
            cx.observe(&claude_console, |_, _, cx| cx.notify()),
            cx.subscribe_in(&claude, window, Self::on_claude_event),
            cx.subscribe_in(&claude_console, window, Self::on_claude_console_event),
            cx.subscribe_in(&terminal_panel, window, Self::on_terminal_panel_event),
            cx.subscribe_in(
                &project_search,
                window,
                |this, _, event, window, cx| match event {
                    ProjectSearchEvent::Open { location, focus } => {
                        this.open_location(location.clone(), *focus, window, cx)
                    }
                    ProjectSearchEvent::OpenFile(path) => {
                        this.open_file(path.clone(), true, window, cx)
                    }
                    ProjectSearchEvent::FocusEditor => this.focus_active(window, cx),
                },
            ),
        ];
        if let Some(flows) = crate::flow_service::global(cx) {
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
            tab_strip: crate::tab_strip::TabStrip::new(tab_scroll.clone()),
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
            tree_open: true,
            revealed: None,
            git,
            _git_subscription: git_subscription,
            left_width,
            left_resizing: false,
            commit_panel: None,
            commit_open: false,
            tree_before_commit: false,
            console_open: false,
            left_before_console: (true, false),
            left_plugin: None,
            left_before_plugin: (true, false),
            pending_left: None,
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
        self.commit_open = false;
        self.console_open = false;
        self.left_plugin = None;
        self.pending_left = None;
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
        self.tree_open = true;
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
            crate::lsp::LspEvent::Notify(notification) => this.notify(notification.clone(), cx),
            // A project problem of a server is over (part 10.5): its card goes.
            crate::lsp::LspEvent::Resolved { server } => {
                this.notification_center.update(cx, |center, cx| {
                    center.expire_where(|card| crate::lsp_status::is_problem_of(card, server), cx)
                })
            }
            crate::lsp::LspEvent::ApplyEdit { server, request } => {
                crate::code_actions::apply_server_edit(this, server.clone(), request.clone(), cx)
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
        stale: impl Fn(&crate::notifications::Notification) -> bool,
        cx: &mut Context<Self>,
    ) {
        self.notification_center
            .update(cx, |center, cx| center.expire_where(stale, cx));
    }

    /// A notification: to the journal and, as its group's display says, a card in the corner.
    pub(crate) fn notify(
        &mut self,
        notification: crate::notifications::Notification,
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

    // --- Overlay windows ---

    /// Opens the overlay window `V`; if it is already open, closes it. Any other open window is
    /// replaced. `build` is called before focus is moved: inside it, `window.focused` is whatever
    /// had focus before (the command palette needs this to collect the actions available to it).
    pub fn toggle_modal<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        self.open_modal(ModalKind::Popup, window, cx, build)
    }

    /// [`Self::toggle_modal`] for a dialog ([`ModalKind::Dialog`]): modal to the window, centered
    /// under the title bar.
    pub fn toggle_dialog<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        self.open_modal(ModalKind::Dialog, window, cx, build)
    }

    /// [`Self::toggle_modal`] for a viewer ([`ModalKind::Viewer`]): over the whole window.
    pub(crate) fn toggle_viewer<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        self.open_modal(ModalKind::Viewer, window, cx, build)
    }

    fn open_modal<V: ManagedView>(
        &mut self,
        kind: ModalKind,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if let Some(modal) = &self.modal
            && modal.view.clone().downcast::<V>().is_ok()
        {
            return self.dismiss_modal(window, cx);
        }
        // Behind a dialog, the window's shortcuts don't open popups (as behind a modal dialog of
        // JetBrains IDEs); a dialog may give way to the next dialog of a flow. A viewer opens over
        // the dialog: its pictures (a plugin's gallery in it).
        if kind != ModalKind::Dialog && self.dialog_open() {
            if kind == ModalKind::Viewer {
                self.open_over(kind, window, cx, build);
            }
            return;
        }
        // Project search is also an overlay window: it gives way without restoring focus.
        if self.project_search.read(cx).is_open() {
            self.project_search.update(cx, |search, cx| search.hide(cx));
            if self
                .project_search
                .focus_handle(cx)
                .contains_focused(window, cx)
            {
                self.focus_active(window, cx);
            }
        }
        if let Some(over) = self.over.take() {
            self.leave_over(over, cx);
        }
        let previous_focus = match self.modal.take() {
            Some(modal) => {
                let previous_focus = modal.previous_focus.clone();
                self.leave(modal, cx);
                previous_focus
            }
            None => window.focused(cx),
        };
        let view = cx.new(|cx| build(window, cx));
        let focus_handle = view.focus_handle(cx);
        let mut subscriptions =
            vec![
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.dismiss_modal(window, cx)
                }),
            ];
        if kind != ModalKind::Dialog {
            subscriptions.push(
                cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                    this.dismiss_modal(window, cx)
                }),
            );
        }
        window.focus(&focus_handle);
        self.modal = Some(Modal {
            view: view.into(),
            kind,
            focus_handle,
            previous_focus,
            anchor: None,
            anchor_corner: Corner::TopLeft,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// A dialog ([`ModalKind::Dialog`]) is open: the window behind it waits.
    pub(crate) fn dialog_open(&self) -> bool {
        self.modal
            .as_ref()
            .is_some_and(|modal| modal.kind == ModalKind::Dialog)
    }

    /// The open overlay window is a `V` (the launchpad highlights the gear for Settings).
    pub(crate) fn modal_is<V: 'static>(&self) -> bool {
        self.modal
            .as_ref()
            .is_some_and(|modal| modal.view.clone().downcast::<V>().is_ok())
    }

    /// Shows the open overlay window at a window point instead of the top center: a popover at the
    /// text it is about (rename). It stays within the window.
    pub fn anchor_modal(&mut self, anchor: Point<Pixels>) {
        self.anchor_modal_at(anchor, Corner::TopLeft);
    }

    /// [`Self::anchor_modal`] with the overlay's `corner` at the point: `BottomLeft` opens it
    /// above a status bar item, as JetBrains' status bar popups (part 10.3).
    pub(crate) fn anchor_modal_at(&mut self, anchor: Point<Pixels>, corner: Corner) {
        if let Some(modal) = &mut self.modal {
            modal.anchor = Some(anchor);
            modal.anchor_corner = corner;
        }
    }

    /// The open overlay window, when it is a `V` (a plugin's picker getting new items, part
    /// 10.3).
    pub(crate) fn modal_view<V: 'static>(&self) -> Option<Entity<V>> {
        self.modal
            .as_ref()
            .and_then(|modal| modal.view.clone().downcast::<V>().ok())
    }

    /// Closes the overlay window. Focus returns to its previous place only if it was inside the
    /// window: on a click outside, focus has already moved to wherever was clicked.
    pub fn dismiss_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_over(window, cx);
        let Some(modal) = self.modal.take() else {
            return;
        };
        if modal.focus_handle.contains_focused(window, cx) || window.focused(cx).is_none() {
            match modal.previous_focus.clone() {
                Some(previous) => window.focus(&previous),
                None => self.focus_active(window, cx),
            }
        }
        self.leave(modal, cx);
        // A plugin's question that waited for the overlay window comes now.
        cx.defer_in(window, |this, window, cx| {
            plugins::ask_pending(this, window, cx)
        });
        cx.notify();
    }

    /// A plugin's form or text question can be shown now: no overlay window is open, or Settings
    /// are and nothing is over them yet — the plugin's own page asked (Other Ways to sign in, an
    /// organization's ID). Otherwise it waits ([`plugins::ask_pending`]).
    pub(crate) fn can_ask_plugin_question(&self) -> bool {
        self.modal.is_none() || (crate::settings_view::is_open(self) && self.over.is_none())
    }

    /// Opens a plugin's dialog: over Settings when they are open ([`Self::over`]), as the overlay
    /// window otherwise.
    pub(crate) fn open_plugin_dialog<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if !crate::settings_view::is_open(self) {
            return self.toggle_dialog(window, cx, build);
        }
        self.open_over(ModalKind::Dialog, window, cx, build);
    }

    /// Opens `V` over the overlay window that is open ([`Self::over`]): a dialog over Settings, a
    /// viewer over a dialog.
    fn open_over<V: ManagedView>(
        &mut self,
        kind: ModalKind,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if let Some(over) = self.over.take() {
            self.leave_over(over, cx);
        }
        let previous_focus = window.focused(cx);
        let view = cx.new(|cx| build(window, cx));
        let focus_handle = view.focus_handle(cx);
        let subscriptions =
            vec![
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.dismiss_over(window, cx)
                }),
            ];
        window.focus(&focus_handle);
        self.over = Some(Modal {
            view: view.into(),
            kind,
            focus_handle,
            previous_focus,
            anchor: None,
            anchor_corner: Corner::TopLeft,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// The window over the overlay window, when it is a `V`: a plugin's dialog over Settings (API
    /// 0.5), the media viewer over a dialog.
    pub(crate) fn over_view<V: 'static>(&self) -> Option<Entity<V>> {
        self.over
            .as_ref()
            .and_then(|over| over.view.clone().downcast::<V>().ok())
    }

    /// Closes the dialog over Settings: they get the focus back, and a plugin's question that
    /// waited comes next.
    pub(crate) fn dismiss_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(over) = self.over.take() else {
            return;
        };
        if over.focus_handle.contains_focused(window, cx) || window.focused(cx).is_none() {
            let back = over
                .previous_focus
                .clone()
                .or_else(|| self.modal.as_ref().map(|modal| modal.focus_handle.clone()));
            match back {
                Some(back) => window.focus(&back),
                None => self.focus_active(window, cx),
            }
        }
        self.leave_over(over, cx);
        cx.defer_in(window, |this, window, cx| {
            plugins::ask_pending(this, window, cx)
        });
        cx.notify();
    }

    /// [`Self::leave`] for the dialog over Settings.
    fn leave_over(&mut self, mut over: Modal, cx: &mut Context<Self>) {
        over._subscriptions.clear();
        self.closed(&over, cx);
        self.leaving_over = crate::motion::enabled().then(|| crate::motion::Leaving::new(over));
    }

    /// A closed overlay window fades out (`crate::motion`): drawn without input — its
    /// subscriptions go now, so it can't close the next one — until its exit ends.
    fn leave(&mut self, mut modal: Modal, cx: &mut Context<Self>) {
        modal._subscriptions.clear();
        self.closed(&modal, cx);
        self.leaving_modal = crate::motion::enabled().then(|| crate::motion::Leaving::new(modal));
    }

    /// An overlay window has just closed, however it went: the plugins hear that their windows
    /// in it are out of sight — a plugin's dialog, the blocks of a plugin's Settings page (API
    /// 0.5).
    fn closed(&mut self, modal: &Modal, cx: &mut Context<Self>) {
        if let Ok(dialog) = modal
            .view
            .clone()
            .downcast::<crate::plugin_dialog::PluginDialog>()
        {
            dialog.update(cx, |dialog, cx| dialog.closed(cx));
        }
        if let Ok(settings) = modal
            .view
            .clone()
            .downcast::<crate::settings_view::SettingsView>()
        {
            settings.update(cx, |settings, cx| settings.closed(cx));
        }
    }

    fn render_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        if self
            .leaving_modal
            .as_ref()
            .is_some_and(|leaving| leaving.done())
        {
            self.leaving_modal = None;
        }
        let mut layers = Vec::new();
        // The backdrop under dialogs, its own layer: it fades in under the first dialog, stays
        // while one dialog gives way to the next, and fades out after the last.
        let dialog = self
            .modal
            .as_ref()
            .is_some_and(|modal| modal.kind == ModalKind::Dialog);
        let dialog_leaving = self
            .leaving_modal
            .as_ref()
            .is_some_and(|leaving| leaving.value.kind == ModalKind::Dialog);
        if dialog || dialog_leaving {
            let target = if dialog { 1. } else { 0. };
            let backdrop = ui::modal_backdrop(ui)
                .id("dialog-backdrop")
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .with_transition_from(
                    "dialog-backdrop-fade",
                    0.,
                    target,
                    crate::motion::FADE,
                    |backdrop, opacity| backdrop.opacity(opacity),
                );
            layers.push(if dialog {
                backdrop.into_any_element()
            } else {
                crate::motion::inert(backdrop).into_any_element()
            });
        }
        // The veil under a viewer, the same way: deeper than a dialog's backdrop.
        let viewer = self
            .modal
            .as_ref()
            .is_some_and(|modal| modal.kind == ModalKind::Viewer);
        let viewer_leaving = self
            .leaving_modal
            .as_ref()
            .is_some_and(|leaving| leaving.value.kind == ModalKind::Viewer);
        if viewer || viewer_leaving {
            let veil = crate::image_popup::veil(ui)
                .id("viewer-veil")
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .with_transition_from(
                    "viewer-veil-fade",
                    0.,
                    if viewer { 1. } else { 0. },
                    crate::motion::FADE,
                    |veil, opacity| veil.opacity(opacity),
                );
            layers.push(if viewer {
                veil.into_any_element()
            } else {
                crate::motion::inert(veil).into_any_element()
            });
        }
        if let Some(leaving) = &self.leaving_modal {
            let progress = leaving.progress(window);
            let modal = &leaving.value;
            let view = div()
                .id(("modal-leaving", modal.view.entity_id().as_u64()))
                .when(modal.kind == ModalKind::Viewer, |view| view.size_full())
                .child(modal.view.clone());
            // It shrinks toward where it came from. Inert inside the placement: an anchored
            // popup is deferred, prepainted after (and outside) whatever is around it.
            let view = match modal.anchor {
                Some(anchor) => crate::motion::leaving_from(view, progress, anchor),
                None => crate::motion::leaving_style(view, progress, Self::modal_origin(modal))
                    .into_any_element(),
            };
            layers.push(Self::place_modal(modal, crate::motion::inert(view)));
        }
        if let Some(modal) = &self.modal {
            // The popup takes the mouse: a click on its row must not reach what lies under it (a
            // plugin's board tab, a tree) — that would take the focus and close the popup before
            // the click's mouse-up chose the row.
            let view = div()
                .occlude()
                .when(modal.kind == ModalKind::Viewer, |view| view.size_full())
                .when(modal.kind == ModalKind::Popup, |view| {
                    view.on_mouse_down_out(
                        cx.listener(|this, _, window, cx| this.dismiss_modal(window, cx)),
                    )
                })
                .child(modal.view.clone());
            // It grows out of where it was called: its anchor point (wherever the window's edges
            // moved it), or the top middle of the window.
            let id = ("modal", modal.view.entity_id().as_u64());
            let view = match modal.anchor {
                Some(anchor) => crate::motion::Appear::pop(Self::modal_origin(modal))
                    .apply_from(id, anchor, view),
                None => crate::motion::Appear::dialog().apply(id, view),
            };
            layers.push(Self::place_modal(modal, view));
        }
        layers.extend(self.render_over(ui, window));
        layers
    }

    /// The dialog over Settings ([`Self::over`]) and its backdrop, which dims Settings and takes
    /// their clicks while it is open.
    fn render_over(&mut self, ui: UiColors, window: &mut Window) -> Vec<AnyElement> {
        if self
            .leaving_over
            .as_ref()
            .is_some_and(|leaving| leaving.done())
        {
            self.leaving_over = None;
        }
        let mut layers = Vec::new();
        if self.over.is_none() && self.leaving_over.is_none() {
            return layers;
        }
        let open = self.over.is_some();
        // A viewer's veil is deeper than a dialog's backdrop.
        let viewer = self
            .over
            .as_ref()
            .or(self.leaving_over.as_ref().map(|leaving| &leaving.value))
            .is_some_and(|over| over.kind == ModalKind::Viewer);
        let backdrop = match viewer {
            true => crate::image_popup::veil(ui),
            false => ui::modal_backdrop(ui),
        };
        let backdrop = backdrop
            .id("over-backdrop")
            .absolute()
            .top(px(TITLE_BAR_HEIGHT))
            .bottom_0()
            .left_0()
            .right_0()
            .with_transition_from(
                "over-backdrop-fade",
                0.,
                if open { 1. } else { 0. },
                crate::motion::FADE,
                |backdrop, opacity| backdrop.opacity(opacity),
            );
        layers.push(if open {
            backdrop.into_any_element()
        } else {
            crate::motion::inert(backdrop).into_any_element()
        });
        if let Some(leaving) = &self.leaving_over {
            let progress = leaving.progress(window);
            let over = &leaving.value;
            let view = div()
                .id(("over-leaving", over.view.entity_id().as_u64()))
                .when(over.kind == ModalKind::Viewer, |view| view.size_full())
                .child(over.view.clone());
            let view = crate::motion::leaving_style(view, progress, Self::modal_origin(over));
            layers.push(Self::place_modal(over, crate::motion::inert(view)));
        }
        if let Some(over) = &self.over {
            let view = div()
                .occlude()
                .when(over.kind == ModalKind::Viewer, |view| view.size_full())
                .child(over.view.clone());
            let view = crate::motion::Appear::dialog()
                .apply(("over", over.view.entity_id().as_u64()), view);
            layers.push(Self::place_modal(over, view));
        }
        layers
    }

    /// The point an overlay window grows out of and shrinks toward, as fractions of its size: the
    /// corner at its anchor, else its top middle.
    fn modal_origin(modal: &Modal) -> (f32, f32) {
        match (modal.anchor, modal.anchor_corner) {
            (None, _) => (0.5, 0.),
            (Some(_), Corner::TopLeft) => (0., 0.),
            (Some(_), Corner::TopRight) => (1., 0.),
            (Some(_), Corner::BottomLeft) => (0., 1.),
            (Some(_), Corner::BottomRight) => (1., 1.),
        }
    }

    /// An overlay window's place: a dialog under the title bar in the middle (over the backdrop),
    /// a viewer over everything under the title bar, a popup at its anchor or under the title bar.
    fn place_modal(modal: &Modal, view: impl IntoElement) -> AnyElement {
        if modal.kind == ModalKind::Viewer {
            return div()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .child(view)
                .into_any_element();
        }
        if modal.kind == ModalKind::Dialog {
            return div()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .pt(px(MODAL_TOP - TITLE_BAR_HEIGHT))
                .child(view)
                .into_any_element();
        }
        match modal.anchor {
            Some(anchor) => deferred(
                anchored()
                    .anchor(modal.anchor_corner)
                    .position(anchor)
                    .snap_to_window_with_margin(px(ui::GAP))
                    .child(view),
            )
            .with_priority(1)
            .into_any_element(),
            None => div()
                .absolute()
                .top(px(MODAL_TOP))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(view)
                .into_any_element(),
        }
    }

    /// Project search is a window over the islands; a click outside closes it.
    /// Closed, it fades out a moment, taking no input.
    fn render_project_search(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let search = self.project_search.read(cx).present(
            div()
                .w(relative(SEARCH_WIDTH))
                .max_w(px(SEARCH_MAX_WIDTH))
                .h_full()
                .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    if this.project_search.read(cx).is_open() {
                        this.hide_project_search(window, cx)
                    }
                }))
                .child(self.project_search.clone()),
        )?;
        Some(
            div()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT + GAP))
                .bottom(px(STATUS_BAR_HEIGHT + GAP))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(search),
        )
    }

    /// Hides project search (on a click outside): focus returns to the editor only if it was still
    /// in the search; otherwise it is already wherever was clicked.
    fn hide_project_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self
            .project_search
            .focus_handle(cx)
            .contains_focused(window, cx);
        self.project_search.update(cx, |search, cx| search.hide(cx));
        if inside || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
    }

    // --- Display ---

    /// The window title "● name — project", derived from the active tab (a terminal tab: "zsh —
    /// project"; without a project: "— Flux"), and a dot on the red button if there are unsaved
    /// changes. We call into the platform only when something has changed.
    fn update_title(&mut self, window: &mut Window, cx: &App) {
        let project = self.root.as_deref().and_then(Path::file_name).map_or_else(
            || "Flux".to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let title = match self.active_item() {
            Some(TabItem::Editor(editor)) => {
                let document = &editor.read(cx).document;
                let modified = if document.is_modified() { "● " } else { "" };
                format!("{modified}{} — {project}", document_name(document))
            }
            Some(TabItem::Terminal(group)) => format!("{} — {project}", group.read(cx).title(cx)),
            Some(TabItem::Diff(view)) => {
                trf("{0} (diff) — {1}", &[&view.read(cx).title(), &project])
            }
            Some(TabItem::Merge(view)) => {
                trf("{0} (merge) — {1}", &[&view.read(cx).title(), &project])
            }
            Some(TabItem::Log(view)) => format!("{} — {project}", view.read(cx).title()),
            Some(TabItem::Claude(chat)) => {
                format!("{} — {project}", chat.read(cx).session().read(cx).title())
            }
            Some(TabItem::Image(view)) => format!("{} — {project}", view.read(cx).title()),
            Some(TabItem::Plugin(_, view)) => format!("{} — {project}", view.read(cx).title()),
            None => project.clone(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let edited = self.tabs.iter().any(|tab| tab.item.is_modified(cx));
        if edited != self.edited {
            window.set_window_edited(edited);
            self.edited = edited;
        }
    }

    /// The title bar on the window frame: space for the traffic lights, the project and branch, the
    /// file search bar in the middle, buttons on the right. A double-click acts like one on a macOS
    /// window title bar. On Windows (part 10.9, `crate::title_bar`) it is the window's caption: the
    /// menu button at the left, the window buttons at the right end.
    fn render_title_bar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let os = title_bar::os();
        let fullscreen = window.is_fullscreen();
        let leading = title_bar::leading(os, fullscreen);
        // The project and ▾: a click shows the recent projects (part 10.4).
        let project = title_bar::clickable_any(os, crate::project_popup::project_chip(self, cx));
        let branch = crate::branches_popup::branch_chip(self, cx)
            .map(|branch| title_bar::clickable_any(os, branch));
        let search =
            (f32::from(window.viewport_size().width) >= TITLE_SEARCH_MIN_WINDOW).then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(title_bar::clickable(
                        os,
                        div()
                            .id("title-search")
                            .w(px(340.))
                            .h(px(26.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded(px(RADIUS_MD))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.input_border)
                            .cursor_pointer()
                            .text_color(ui.dim)
                            .hover(move |style| {
                                style
                                    .border_color(ui.elevated_border)
                                    .text_color(ui.text_muted)
                            })
                            .active(crate::motion::press)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(file_finder::Toggle.boxed_clone(), cx)
                            })
                            .child(icon(IconName::Search, ui.dim).size(px(13.)))
                            .child(div().flex_1().child(tr("Search files")))
                            .children(
                                ui::shortcut_for(&file_finder::Toggle, cx)
                                    .map(|keys| ui::keys(&keys, ui)),
                            ),
                    ))
            });
        let button =
            |id: &'static str, name: IconName, label: &'static str, action: Box<dyn Action>| {
                let keys = ui::shortcut_for(action.as_ref(), cx);
                title_bar::clickable(
                    os,
                    ui::icon_button(id, name, ui)
                        .tooltip(ui::tooltip(label, keys))
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(action.boxed_clone(), cx)
                        }),
                )
            };
        // Windows: the menu bar's menus behind a button where the traffic lights are on macOS.
        let menu = (os == KeyOs::Windows).then(|| {
            title_bar::clickable(
                os,
                ui::icon_button("title-menu", IconName::Menu, ui)
                    .tooltip(ui::tooltip(tr("Main Menu"), None))
                    .on_click(cx.listener(|this, _, window, cx| this.open_main_menu(window, cx))),
            )
        });
        let window_buttons = title_bar::render_window_buttons(
            title_bar::window_buttons(os, fullscreen, true, window.is_maximized()),
            ui,
        );
        let bar = div()
            .id("title-bar")
            .relative()
            .flex_none()
            .h(px(TITLE_BAR_HEIGHT))
            .pl(px(leading))
            .pr(px(title_bar::trailing(os, fullscreen)))
            .flex()
            .items_center()
            .gap_2()
            .when(title_bar::handles_double_click(os), |bar| {
                bar.on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
            });
        title_bar::caption(os, bar)
            .children(search)
            .children(menu)
            .child(project)
            .children(branch)
            .child(div().flex_1())
            .child(button(
                "title-find-in-files",
                IconName::FindInFiles,
                tr("Find in Files"),
                project_search::Toggle.boxed_clone(),
            ))
            .child(button(
                "title-commands",
                IconName::Command,
                tr("Command Palette"),
                command_palette::Toggle.boxed_clone(),
            ))
            .children(window_buttons)
    }

    /// The title bar's menu button on Windows (part 10.9): the menu bar's menus in Flux's own
    /// popup (`app_menu::popup`), right under the button.
    fn open_main_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let os = title_bar::os();
        let menu = cx.new(|cx| crate::app_menu::popup(ContextMenu::new(window, cx), os));
        let position = point(
            px(title_bar::leading(os, window.is_fullscreen())),
            px(TITLE_BAR_HEIGHT - 4.),
        );
        self.show_menu(menu, position, window, cx);
    }

    /// Status bar on the window frame: message on the left; position, cursors, language, and line
    /// endings on the right. Status bar on the window frame: on the left, a message or the path of
    /// the active file; on the right, the position, cursors, language as a colored badge (the file
    /// type color), and line endings.
    /// The bell at the right end of the status bar: the unread count (red with unread errors); a
    /// click shows or hides the Notifications window.
    fn render_bell(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let center = self.notification_center.read(cx);
        let unread = center.unread_count();
        // The count grew: the badge bumps and the bell wobbles once (`crate::badge`).
        let mut bell = self.bell.get();
        let grew = bell.track(unread, BELL_WOBBLE);
        self.bell.set(bell);
        let bump = crate::badge::progress(grew, window);
        let wobble = grew.map_or(1., |since| {
            crate::motion::animate(since, BELL_WOBBLE, window)
        });
        // Swings to the sides, dying down.
        let swing =
            BELL_SWING * (wobble * BELL_SWINGS * std::f32::consts::TAU).sin() * (1. - wobble);
        let color = if center.unread_kind() == Some(notifications::NotificationKind::Error) {
            ui.error
        } else {
            ui.accent_text
        };
        let open = self.journal_open;
        div().flex_none().pr(px(GAP + 2.)).child(
            div()
                .id("status-bell")
                .h(px(20.))
                .px_1()
                .flex()
                .items_center()
                .gap_1()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .when(open, |bell| bell.bg(ui.accent_soft))
                .when(!open, |bell| bell.hover(move |style| style.bg(ui.hover)))
                .tooltip(ui::tooltip(tr("Notifications"), None))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(notifications_panel::Toggle), cx)
                })
                .child(
                    div()
                        .when(swing != 0., |icon| {
                            icon.transform_translate(px(swing), px(0.))
                        })
                        .child(
                            icon(
                                IconName::Bell,
                                if open {
                                    ui.accent_text
                                } else if unread > 0 {
                                    color
                                } else {
                                    ui.text_muted
                                },
                            )
                            .size(px(13.)),
                        ),
                )
                .when(unread > 0, |bell| {
                    bell.child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(color)
                            .map(|badge| crate::badge::bump_style(badge, bump))
                            .child(if unread > 99 {
                                "99+".to_string()
                            } else {
                                unread.to_string()
                            }),
                    )
                }),
        )
    }

    fn render_status_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        // The country check's flag, at the end of every kind of bar (part «Флаг страны»).
        let region = crate::region_status::status_item;
        let bar = div()
            .flex_none()
            .h(px(STATUS_BAR_HEIGHT))
            .px(px(GAP + 6.))
            .flex()
            .items_center()
            .gap_3()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted);
        let editor = match self.active_item() {
            Some(TabItem::Editor(editor)) => editor,
            Some(TabItem::Terminal(group)) => return self.terminal_status(bar, &group, cx),
            Some(TabItem::Diff(view)) => match view.read(cx).working_copy().cloned() {
                Some(editor) => editor,
                None => {
                    let path = self.display_path(view.read(cx).path());
                    let text = div().flex_1().min_w_0().truncate().child(path.clone());
                    return bar.child(status_text(&path, text)).children(region(cx));
                }
            },
            Some(TabItem::Log(_) | TabItem::Claude(_) | TabItem::Plugin(..)) => {
                let left: SharedString = self.status_message.clone().unwrap_or_default();
                return bar
                    .child(status_text(
                        &left,
                        div().flex_1().min_w_0().truncate().child(left.clone()),
                    ))
                    .children(crate::git::status_item(self.git.read(cx), ui))
                    .children(region(cx));
            }
            Some(TabItem::Merge(view)) => {
                let path = self.display_path(view.read(cx).path());
                let left: SharedString = match &self.status_message {
                    Some(message) => message.clone(),
                    None => path.into(),
                };
                return bar
                    .child(status_text(
                        &left,
                        div().flex_1().min_w_0().truncate().child(left.clone()),
                    ))
                    .children(crate::git::status_item(self.git.read(cx), ui))
                    .children(region(cx));
            }
            // A picture: its file's path (a chat's picture — its name).
            Some(TabItem::Image(view)) => {
                let left: SharedString = match (&self.status_message, view.read(cx).path()) {
                    (Some(message), _) => message.clone(),
                    (None, Some(path)) => self.display_path(path).into(),
                    (None, None) => view.read(cx).title(),
                };
                return bar
                    .child(status_text(
                        &left,
                        div().flex_1().min_w_0().truncate().child(left.clone()),
                    ))
                    .children(crate::git::status_item(self.git.read(cx), ui))
                    .children(region(cx));
            }
            None => {
                let text = match &self.root {
                    Some(root) => tilde(root),
                    None => trf(
                        "No project — open a folder with {0}",
                        &[&crate::keymap::shortcut("workspace::Open", "cmd-o")],
                    ),
                };
                return bar
                    .child(status_text(
                        &text,
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(ui.dim)
                            .child(text.clone()),
                    ))
                    .children(region(cx));
            }
        };
        let editor_id = editor.entity_id();
        let editor = editor.read(cx);
        let status = editor.status_info();
        let path = editor.document.path();
        let file = file_icon(&editor.document.display_name(), &ui);
        let (key, left): (SharedString, _) = match status.message {
            Some(message) => (
                message.clone(),
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .min_w_0()
                    .text_color(ui.foreground)
                    .child(icon(IconName::Info, ui.info).size(px(13.)))
                    .child(div().truncate().child(message)),
            ),
            None => {
                let path: SharedString = match path {
                    Some(path) => self.display_path(path).into(),
                    None => tr("Untitled").into(),
                };
                (
                    path.clone(),
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .child(file.render().size(px(13.)))
                        .child(div().truncate().child(path)),
                )
            }
        };
        let item = |text: String| div().flex_none().whitespace_nowrap().child(text);
        bar.child(status_text(
            &key,
            div().flex_1().min_w_0().flex().child(left),
        ))
        .child(item(trf(
            "Ln {0}, Col {1}",
            &[&status.line, &status.column],
        )))
        .when(status.cursors > 1, |bar| {
            bar.child(ui::badge(
                trn(status.cursors, "{n} cursor", "{n} cursors"),
                ui.accent_text,
            ))
        })
        .child(
            div()
                .flex_none()
                .h(px(20.))
                .px_2()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(10.))
                .bg(UiColors::tint(file.color, 0.12))
                .text_color(file.color)
                .child(div().size(px(6.)).rounded(px(3.)).bg(file.color))
                .child(item(status.language)),
        )
        .children(crate::diagnostics::status_item(editor, ui))
        .children(crate::git::status_item(self.git.read(cx), ui))
        .children(crate::lsp::status_item(
            self.lsp.read(cx),
            Some(editor_id),
            ui,
        ))
        .child(item(status.line_ending.to_string()).text_color(ui.dim))
        .children(region(cx))
    }

    /// The status bar under a terminal tab: a message for a few seconds, otherwise the active
    /// terminal's process and directory.
    fn terminal_status(
        &self,
        bar: gpui::Div,
        group: &Entity<TerminalGroup>,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let ui = Theme::ui(cx);
        let region = crate::region_status::status_item;
        if let Some(message) = &self.status_message {
            return bar
                .child(status_text(
                    message,
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .text_color(ui.foreground)
                        .child(icon(IconName::Info, ui.info).size(px(13.)))
                        .child(div().truncate().child(message.clone())),
                ))
                .children(region(cx));
        }
        let view = group.read(cx).active_view();
        let view = view.read(cx);
        let directory = view.cwd.as_deref().map(tilde);
        // A terminal's process and directory change as it works: they fade in only with the tab.
        bar.child(status_text(
            &format!("terminal-{}", group.entity_id()),
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_1p5()
                .child(icon(IconName::Terminal, ui.green).size(px(13.)))
                .child(
                    div()
                        .flex_none()
                        .text_color(ui.foreground)
                        .child(view.label()),
                )
                .children(directory.map(|directory| div().truncate().child(directory))),
        ))
        .children(region(cx))
    }

    /// Display path: relative to the project root, or with `~` outside it.
    fn display_path(&self, path: &Path) -> String {
        match self
            .root
            .as_deref()
            .and_then(|root| path.strip_prefix(root).ok())
        {
            Some(relative) => relative.display().to_string(),
            None => tilde(path),
        }
    }

    fn render_start(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Shortcut hints are looked up along the focus path of the last drawn frame. When the start
        // screen appears (the last tab closed), that frame didn't have it, and the hints would stay
        // empty until something else redraws the window: draw it once more. Callbacks for the next
        // frame run before that frame is drawn, so this is scheduled from the drawing itself.
        if !self.start_drawn {
            self.start_drawn = true;
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        // No tab strip meanwhile: the next tabs pop in.
        self.tab_strip.clear();
        let branch = self.git.read(cx).branch_label(None);
        let screen = StartScreen {
            root: self.root.as_deref(),
            branch: branch.as_ref().map(|branch| branch.as_ref()),
            recent: &self.recent,
            notice: self.notice.as_ref(),
            loading: self.loading > 0,
        };
        div()
            .flex_1()
            .min_h_0()
            .child(start_screen::render(screen, cx))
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
        let root =
            div()
                .key_context("Workspace")
                .track_focus(&self.focus_handle)
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .bg(ui.frame)
                .text_color(ui.foreground)
                .font_family(theme::UI_FONT)
                .text_size(px(theme::TEXT_MD))
                .on_action(cx.listener(Self::open))
                // Windows' title bar has the menu; on macOS the menu bar is the system's.
                .when(title_bar::os() == KeyOs::Windows, |root| {
                    root.on_action(cx.listener(|this, _: &ShowMainMenu, window, cx| {
                        this.open_main_menu(window, cx)
                    }))
                })
                // Language server navigation and refactoring.
                .map(|root| crate::navigation::actions(root, cx))
                .on_action(
                    cx.listener(|this, _: &crate::settings_view::Toggle, window, cx| {
                        crate::settings_view::toggle(this, window, cx)
                    }),
                )
                .map(|root| crate::lsp::workspace_actions(root, cx))
                .map(|root| crate::code_actions::workspace_actions(root, cx))
                .map(|root| crate::git::workspace_actions(root, cx))
                .map(|root| crate::vcs_menu::workspace_actions(root, cx))
                .map(|root| crate::branches_popup::workspace_actions(root, cx))
                .map(|root| crate::project_popup::workspace_actions(root, cx))
                .map(|root| crate::branch_dialogs::workspace_actions(root, cx))
                .map(|root| crate::git_sync::workspace_actions(root, cx))
                .map(|root| crate::compare_dialog::workspace_actions(root, cx))
                .map(|root| crate::stash_panel::workspace_actions(root, cx))
                .map(|root| crate::conflicts_dialog::workspace_actions(root, cx))
                .map(|root| crate::log_actions::workspace_actions(root, cx))
                .map(|root| crate::rebase_dialog::workspace_actions(root, cx))
                .map(|root| crate::blame::workspace_actions(root, cx))
                .map(|root| crate::plugins::workspace_actions(root, cx))
                .map(|root| crate::quick_switch::workspace_actions(root, cx))
                .map(|root| crate::editor_menu::workspace_actions(root, cx))
                .map(|root| crate::task_contexts::workspace_actions(root, cx))
                .map(|root| Self::claude_actions(root, claude_chat, cx))
                .on_action(
                    cx.listener(|this, _: &crate::flows_view::Toggle, window, cx| {
                        this.toggle_flows(window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, _: &crate::flows_view::Open, window, cx| {
                        this.open_flows(window, cx)
                    }),
                )
                .on_action(cx.listener(|this, action: &OpenProject, window, cx| {
                    this.open_project(action.0.clone(), Vec::new(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &NewFile, window, cx| {
                    this.add_document(Document::from_text(""), window, cx)
                }))
                // Esc in the editor: an open find bar is closed before the editor clears its selection;
                // when there is nothing to clear (the editor passes Esc on), project search is closed.
                .capture_action(cx.listener(|this, _: &editor::Cancel, window, cx| {
                    if this.find_bar.read(cx).is_open() {
                        this.find_bar.update(cx, |bar, cx| bar.close(window, cx));
                        cx.stop_propagation();
                    }
                }))
                .on_action(cx.listener(|this, _: &editor::Cancel, _, cx| {
                    if this.project_search.read(cx).is_open() {
                        this.project_search
                            .update(cx, |search, cx| search.close(cx));
                    }
                }))
                .on_action(cx.listener(|this, _: &editor::Save, _, cx| {
                    if let Some(editor) = this.active_editor() {
                        editor.update(cx, |editor, cx| editor.save(cx).detach());
                    }
                }))
                .on_action(cx.listener(Self::close_active_tab))
                .on_action(cx.listener(Self::close_window))
                .on_action(cx.listener(|this, _: &NextTab, window, cx| this.cycle(1, window, cx)))
                .on_action(cx.listener(|this, _: &PrevTab, window, cx| this.cycle(-1, window, cx)))
                .on_action(cx.listener(|this, action: &ActivateTab, window, cx| {
                    this.activate(action.0, window, cx)
                }))
                .on_action(cx.listener(|this, _: &LastTab, window, cx| {
                    this.activate(this.tabs.len().saturating_sub(1), window, cx)
                }))
                .on_action(
                    cx.listener(|this, _: &command_palette::Toggle, window, cx| {
                        command_palette::toggle(this, window, cx)
                    }),
                )
                .on_action(cx.listener(|this, _: &file_finder::Toggle, window, cx| {
                    file_finder::toggle(this, window, cx)
                }))
                .on_action(cx.listener(|this, _: &go_to_line::Toggle, window, cx| {
                    go_to_line::toggle(this, window, cx)
                }))
                .on_action(cx.listener(|this, _: &find_bar::Deploy, window, cx| {
                    this.deploy_find(false, window, cx)
                }))
                .on_action(
                    cx.listener(|this, _: &find_bar::DeployReplace, window, cx| {
                        this.deploy_find(true, window, cx)
                    }),
                )
                .on_action(cx.listener(|this, _: &find_bar::FindNext, window, cx| {
                    this.find_bar
                        .update(cx, |bar, cx| bar.select_next(false, window, cx))
                }))
                .on_action(cx.listener(|this, _: &find_bar::FindPrevious, window, cx| {
                    this.find_bar
                        .update(cx, |bar, cx| bar.select_next(true, window, cx))
                }))
                .on_action(cx.listener(|this, _: &file_tree::ToggleOpen, window, cx| {
                    this.toggle_tree(window, cx)
                }))
                .on_action(
                    cx.listener(|this, _: &crate::git::ToggleGitWindow, window, cx| {
                        this.toggle_git_window(window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, action: &crate::git::ShowCommitInLog, window, cx| {
                        this.show_commit_in_log(action.repo, &action.oid, window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, action: &crate::git::ShowHistory, window, cx| {
                        this.show_history(&action.path, action.lines, window, cx)
                    }),
                )
                .on_action(cx.listener(|this, _: &git_window::HideWindow, window, cx| {
                    this.hide_git_window(window, cx)
                }))
                .on_action(
                    cx.listener(|this, _: &terminal_panel::TogglePanel, window, cx| {
                        this.toggle_terminal(window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, _: &crate::launchpad::ToggleTerminal, window, cx| {
                        this.toggle_launchpad_terminal(window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, _: &terminal_panel::NewTerminal, window, cx| {
                        this.new_terminal(window, cx)
                    }),
                )
                // ⇧Esc hides the panel only from one of its terminals.
                .on_action(
                    cx.listener(|this, _: &terminal_panel::HidePanel, window, cx| {
                        if this.terminal_panel.read(cx).contains_focus(window, cx) {
                            this.hide_terminal(window, cx)
                        }
                    }),
                )
                .on_action(
                    cx.listener(|this, _: &notifications_panel::Toggle, window, cx| {
                        this.toggle_notifications(window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, action: &plugins::ToggleToolWindow, window, cx| {
                        let key = this
                            .plugins
                            .read(cx)
                            .tool_windows()
                            .iter()
                            .find(|tool| tool.plugin == action.plugin && tool.id == action.window)
                            .map(|tool| tool.key);
                        if let Some(key) = key {
                            this.toggle_plugin_tool(key, true, window, cx)
                        }
                    }),
                )
                .on_action(cx.listener(|this, _: &file_tree::ToggleFocus, window, cx| {
                    this.toggle_tree_focus(window, cx)
                }))
                .on_action(
                    cx.listener(|this, _: &crate::launchpad::ToggleCommit, window, cx| {
                        this.toggle_launchpad_commit(window, cx)
                    }),
                )
                .on_action(cx.listener(|this, _: &project_search::Toggle, window, cx| {
                    // Project search and other overlay windows are never open at the same time; behind
                    // a dialog, it doesn't open.
                    if this.dialog_open() {
                        return;
                    }
                    this.dismiss_modal(window, cx);
                    let seed = this
                        .active_editor()
                        .and_then(|editor| editor.read(cx).search_seed());
                    this.project_search
                        .update(cx, |search, cx| search.toggle(seed, window, cx))
                }));
        // An SVG's text in front: its picture is a command away (Text | Preview's Preview).
        let svg_text = self
            .active_editor()
            .and_then(|editor| editor.read(cx).document.path().map(Path::to_path_buf))
            .filter(|path| image_view::is_svg(path));
        let root = root.when_some(svg_text, |root, path| {
            root.on_action(
                cx.listener(move |this, _: &image_view::ShowPreview, window, cx| {
                    this.open_image(ImageSource::File(path.clone()), true, window, cx)
                }),
            )
        });
        #[cfg(feature = "scenario")]
        let root = root.on_action(cx.listener(
            |this, _: &image_view::scenario::PreviewScenarioImage, window, cx| {
                let Some(path) = std::env::var_os("FLUX_SCENARIO_PREVIEW_IMAGE") else {
                    return;
                };
                let Ok(data) = fs::read(&path) else {
                    return;
                };
                let source = ImageSource::Bytes {
                    name: "image-1.png".to_string(),
                    media_type: "image/png".to_string(),
                    data: data.into(),
                };
                this.open_image(source, true, window, cx)
            },
        ));
        #[cfg(feature = "scenario")]
        let root = root.on_action(cx.listener(
            |this, _: &crate::image_popup::scenario::PreviewScenarioImages, window, cx| {
                if let Some((pictures, index)) = crate::image_popup::scenario::pictures() {
                    crate::image_popup::open(this, pictures, index, window, cx)
                }
            },
        ));
        #[cfg(feature = "scenario")]
        let root = root.on_action(cx.listener(
            |this, _: &notifications_panel::demo::FillDemo, _, cx| {
                this.notification_center
                    .update(cx, notifications_panel::demo::fill)
            },
        ));
        // The window frame: the title bar, the launchpad and the islands (the tree on the left; on
        // the right, the tabs, the find bar, and the text, a terminal tab, or the start screen; under
        // them, the terminal panel), the status bar. On top: project search and overlay windows.
        if self.tab_drop.is_some() && !cx.has_active_drag() {
            self.tab_drop = None;
        }
        // The look of the window (part 10.4): Islands with gaps on the glass, or Flat panels edge
        // to edge, divided by lines.
        let style = ui::style(cx);
        let flat = style == crate::settings::UiStyle::Flat;
        let gap = ui::island_gap(style);
        let line = ui.island_border;
        // The island clips what doesn't fit (the start screen above an open terminal panel);
        // popups are deferred and escape it.
        let main = ui::island(ui, style)
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col();
        // A terminal tab dragged from the panel can be dropped anywhere in the editor area; on the
        // tab strip, it lands where the marker shows.
        let drop_terminal = cx.listener(|this, dragged: &DraggedTerminal, window, cx| {
            // A tab of the editor area dropped back onto it stays where it is.
            if this.index_of_terminal(&dragged.group).is_none() {
                this.move_terminal_to_editor(dragged.group.clone(), None, window, cx)
            }
        });
        let drop_log = cx.listener(|this, dragged: &DraggedLogTab, window, cx| {
            if this.index_of_log(&dragged.view).is_none() {
                this.move_log_to_editor(dragged.view.clone(), None, window, cx)
            }
        });
        let body = move |content: AnyElement| {
            div()
                .flex_1()
                .min_h_0()
                .on_drop(drop_terminal)
                .on_drop(drop_log)
                .child(content)
        };
        let main = match self.active_item() {
            Some(item) => {
                // The first tab in place of the start screen: the editor area fades in.
                if std::mem::take(&mut self.start_drawn) && crate::motion::enabled() {
                    self.fade_in = Some(Instant::now());
                }
                let fade = self
                    .fade_in
                    .map(|since| crate::motion::animate(since, crate::motion::FADE, window))
                    .filter(|fade| *fade < 1.);
                if fade.is_none() {
                    self.fade_in = None;
                }
                self.retry_tab_scroll(window, cx);
                let content = match &item {
                    // Fading in, drawn anew each frame: a cached view keeps the opacity it was
                    // painted with.
                    TabItem::Editor(editor) if fade.is_some() => editor.clone().into_any_element(),
                    // A cached view: drawn again only when notified, so that a frame for something
                    // else (a working session's pulse, streamed text) doesn't lay the editor out
                    // again (2026-10-16: ~18 % of such a frame).
                    TabItem::Editor(editor) => AnyView::from(editor.clone())
                        .cached(StyleRefinement::default().size_full())
                        .into_any_element(),
                    TabItem::Terminal(group) => group.clone().into_any_element(),
                    TabItem::Diff(view) => view.clone().into_any_element(),
                    TabItem::Merge(view) => view.clone().into_any_element(),
                    TabItem::Log(view) => view.clone().into_any_element(),
                    TabItem::Claude(chat) => chat.clone().into_any_element(),
                    TabItem::Image(view) => view.clone().into_any_element(),
                    TabItem::Plugin(_, view) => view.clone().into_any_element(),
                };
                // A file Flux has no language for, while the catalog has one: the banner of a
                // plugin to install, as JetBrains IDEs suggest one (stage 8.3).
                let suggestion = item.editor().cloned().and_then(|editor| {
                    crate::plugin_suggestions::banner(self, &editor, window, cx)
                });
                let svg_bar = item.editor().and_then(|editor| self.svg_bar(editor, cx));
                let area = div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when_some(fade, |area, fade| area.opacity(fade));
                let area = area
                    .child(self.render_tab_bar(window, cx))
                    .children(suggestion)
                    .children(svg_bar)
                    // The find bar slides away after it closed, taking no input.
                    .when(
                        item.editor().is_some() && self.find_bar.read(cx).is_shown(),
                        |main| match self.find_bar.read(cx).is_open() {
                            true => main.child(self.find_bar.clone()),
                            false => main.child(crate::motion::inert(self.find_bar.clone())),
                        },
                    )
                    .child(body(
                        div()
                            .size_full()
                            .pt_1p5()
                            .pb_2()
                            // Only a terminal of the editor area can move to the panel: the command
                            // is offered there.
                            .when(item.log().is_some(), |area| {
                                area.on_action(cx.listener(
                                    |this, _: &git_window::MoveToPanel, window, cx| {
                                        if let Some(view) =
                                            this.active_item().and_then(|item| item.log().cloned())
                                        {
                                            this.move_log_to_panel(view, None, window, cx)
                                        }
                                    },
                                ))
                            })
                            .when(item.terminal().is_some(), |area| {
                                area.on_action(cx.listener(
                                    |this, _: &terminal_panel::MoveToPanel, window, cx| {
                                        this.move_to_panel(window, cx)
                                    },
                                ))
                            })
                            .child(content)
                            .into_any_element(),
                    ));
                main.child(area)
            }
            None => main.child(body(self.render_start(window, cx).into_any_element())),
        };
        // The islands of tool windows glide open and closed (`IslandGlide`, `island_slot`); their
        // sizes across the window are their tools' and their borders.
        let border = if flat { 1. } else { 2. };
        // The left island: the tree, the commit window, the console, or a plugin's tool window.
        let left_tool = self.left_tool();
        self.left_resizing &= cx.has_active_drag();
        let tree = self.left_glide.frame(left_tool, window).and_then(|frame| {
            let animating = frame.open < 1. || frame.replaced.is_some();
            let tool = self.render_left_tool(frame.tool, !animating, cx)?;
            let tool = if matches!(frame.tool, LeftTool::Console | LeftTool::Plugin(_)) {
                let center = ui::resize_handle_center(style);
                div()
                    .relative()
                    .flex_none()
                    .w(px(self.left_width.get()))
                    .h_full()
                    .on_drag_move(cx.listener(
                        move |this, event: &DragMoveEvent<ui::DraggedLeftIslandEdge>, _, cx| {
                            let width = f32::from(event.event.position.x - event.bounds.left());
                            this.left_width.set(width - center);
                            this.left_resizing = true;
                            cx.notify();
                        },
                    ))
                    .child(tool)
                    .child(ui::left_island_resize_handle(
                        "left-tool-resize",
                        self.left_resizing,
                        center,
                        ui,
                    ))
                    .into_any_element()
            } else {
                tool
            };
            let replaced = frame.replaced.and_then(|(old, progress)| {
                Some((self.render_left_tool(old, false, cx)?, progress))
            });
            let island = ui::island(ui, style)
                .flex_none()
                .h_full()
                .when(flat, |tree| tree.border_r_1().border_color(line));
            let full = self.left_width.get() + border;
            let slot = island_slot(Side::Left, frame.open, full, gap, island, tool, replaced);
            Some(if frame.leaving {
                crate::motion::inert(slot).into_any_element()
            } else {
                slot
            })
        });
        // The editor island and, under it, the terminal panel or the Git window; the tree stays
        // full height. A panel terminal can move to the editor area: the command is offered inside
        // the panel.
        let bottom_tool = self.bottom_tool();
        let bottom = self
            .bottom_glide
            .frame(bottom_tool, window)
            .and_then(|frame| {
                let max =
                    f32::from(window.viewport_size().height) * ui::BottomIslandHeight::MAX_SHARE;
                let height = self.bottom_height.get_within(max);
                let animating = frame.open < 1. || frame.replaced.is_some();
                let tool = self.render_bottom_tool(frame.tool, (!animating).then_some(height))?;
                let replaced = frame.replaced.and_then(|(old, progress)| {
                    Some((self.render_bottom_tool(old, None)?, progress))
                });
                let island = ui::island(ui, style)
                    .flex_none()
                    .when(flat, |island| island.border_t_1().border_color(line))
                    .on_action(
                        cx.listener(|this, _: &git_window::MoveToEditor, window, cx| {
                            this.move_log_tab_to_editor(window, cx)
                        }),
                    )
                    .on_action(cx.listener(
                        |this, _: &terminal_panel::MoveToEditor, window, cx| {
                            this.move_to_editor(window, cx)
                        },
                    ));
                let full = height + border;
                let slot = island_slot(Side::Bottom, frame.open, full, gap, island, tool, replaced);
                Some(if frame.leaving {
                    crate::motion::inert(slot).into_any_element()
                } else {
                    slot
                })
            });
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(main)
            .children(bottom);
        // The island on the right: a tool window (Notifications, a plugin's), full height like the
        // tree.
        let right = self
            .right_glide
            .frame(self.right_tool, window)
            .map(|frame| {
                let animating = frame.open < 1. || frame.replaced.is_some();
                let tool = self.render_right_tool(frame.tool, !animating, cx);
                let replaced = frame
                    .replaced
                    .map(|(old, progress)| (self.render_right_tool(old, false, cx), progress));
                let island = ui::island(ui, style)
                    .flex_none()
                    .h_full()
                    .when(flat, |island| island.border_l_1().border_color(line))
                    .on_action(
                        cx.listener(|this, _: &notifications_panel::Hide, window, cx| {
                            this.hide_right(window, cx)
                        }),
                    )
                    .on_action(cx.listener(
                        |this, _: &notifications_panel::FocusEditor, window, cx| {
                            this.focus_active(window, cx)
                        },
                    ))
                    .on_action(cx.listener(
                        |this, _: &notifications_panel::OpenSettings, window, cx| {
                            crate::settings_view::open(
                                this,
                                crate::settings_view::Section::Notifications,
                                window,
                                cx,
                            )
                        },
                    ));
                let full = self.right_width.get() + border;
                let slot = island_slot(Side::Right, frame.open, full, gap, island, tool, replaced);
                if frame.leaving {
                    crate::motion::inert(slot).into_any_element()
                } else {
                    slot
                }
            });
        // The cards in the corner, unless the journal is in sight (then they go there).
        let cards = (!self.journal_open)
            .then(|| notifications::overlay(self.notification_center.read(cx).cards(), cx))
            .flatten();
        // The journal over everything on the right; a click beside it hides it.
        let journal = self.journal_open.then(|| {
            div()
                .id("journal-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_journal(window, cx)),
                )
                .child(
                    ui::island(ui, style)
                        .id("journal")
                        .absolute()
                        .top(px(ui::TITLE_BAR_HEIGHT + gap))
                        .right(px(gap))
                        .bottom(px(ui::STATUS_BAR_HEIGHT + gap))
                        .w(px(self.right_width.get()))
                        .shadow_lg()
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_action(cx.listener(
                            |this, _: &notifications_panel::Hide, window, cx| {
                                this.close_journal(window, cx)
                            },
                        ))
                        .on_action(cx.listener(
                            |this, _: &notifications_panel::FocusEditor, window, cx| {
                                this.focus_active(window, cx)
                            },
                        ))
                        .on_action(cx.listener(
                            |this, _: &notifications_panel::OpenSettings, window, cx| {
                                crate::settings_view::open(
                                    this,
                                    crate::settings_view::Section::Notifications,
                                    window,
                                    cx,
                                )
                            },
                        ))
                        .child(self.notifications_panel.clone()),
                )
        });
        let flows_visibility = self.flows_visibility();
        let switching_flows = self
            .flows_transition
            .is_some_and(|(since, _)| crate::motion::running(since, crate::motion::FADE));
        if switching_flows {
            window.request_animation_frame();
        } else {
            self.flows_transition = None;
        }
        let workspace_islands = (!self.flows_open || switching_flows).then(|| {
            let layer = div()
                .absolute()
                .inset_0()
                .flex()
                .gap(px(gap))
                .opacity(1. - flows_visibility)
                .children(tree)
                .child(main)
                .children(right);
            if self.flows_open {
                crate::motion::inert(layer).into_any_element()
            } else {
                layer.into_any_element()
            }
        });
        let flows_island = (self.flows_open || switching_flows).then(|| {
            let layer = ui::island(ui, style)
                .absolute()
                .inset_0()
                .overflow_hidden()
                .children(self.flows_view.clone());
            let layer = crate::motion::Appear::fade()
                .scale(0.985)
                .style(layer, flows_visibility);
            if self.flows_open {
                layer.into_any_element()
            } else {
                crate::motion::inert(layer).into_any_element()
            }
        });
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
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(self.render_status_bar(cx)))
                    // The plugins' items stay whatever the tab (part 10.3): the active task, the
                    // next meeting.
                    .children(plugins::status_bar_items(self, cx))
                    // They fade in as they come (`crate::motion`).
                    .children(self.render_claude_status(cx).map(|status| {
                        crate::motion::Appear::fade()
                            .apply("claude-status", div().flex_none().child(status))
                    }))
                    // A voice message playing anywhere in Flux (FluxGram part 4): who, ⏸.
                    .children(crate::now_playing::status_item(cx))
                    // Flux's memory, when Settings → Memory turns it on (release 0.9.0).
                    .children(crate::memory_status::status_item(cx))
                    // An update of Flux on its way (part 10.8): the download, a restart to finish.
                    .children(crate::updates::status_item(cx).map(|update| {
                        crate::motion::Appear::fade()
                            .apply("update-status", div().flex_none().child(update))
                    }))
                    .child(self.render_bell(window, cx)),
            )
            .children(cards)
            .children(journal)
            .children(self.render_project_search(cx))
            .children(self.render_modal(window, cx))
            .child(crate::context_menu::ContextMenu::slot(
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

// --- Claude Code (stage 9) ---

impl Workspace {
    /// The Claude actions of the window. Those of a session are there only while one is current
    /// (the palette lists what can run); with Claude Code off in the settings, none are.
    fn claude_actions(root: gpui::Div, has_chat: bool, cx: &mut Context<Self>) -> gpui::Div {
        let root = root
            .on_action(cx.listener(|this, _: &claude::ToggleClaude, window, cx| {
                this.toggle_claude(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &launchpad::ToggleClaude, window, cx| {
                    this.toggle_claude_icon(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &claude::OpenSettings, window, cx| {
                crate::settings_view::open(this, crate::settings_view::Section::Claude, window, cx)
            }))
            .on_action(cx.listener(|this, _: &claude::CheckAgain, _, cx| {
                this.claude.update(cx, |store, cx| store.check(cx))
            }));
        if !claude::enabled(cx) {
            return root;
        }
        root.on_action(cx.listener(|this, _: &claude::NewSession, window, cx| {
            this.new_claude_session(window, cx)
        }))
        .on_action(
            cx.listener(|this, action: &claude::NewSessionWithAgent, window, cx| {
                this.new_agent_session(&action.0, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &claude::SignIn, window, cx| this.claude_sign_in(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &claude::AddSelectionToClaude, window, cx| {
                this.add_selection_to_claude(window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &claude::ShowSession, window, cx| {
                this.show_claude_session(action.0, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &claude::TypeInTerminal, window, cx| {
                this.type_in_terminal(action.0.clone(), false, window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &claude::ResumeSession, window, cx| {
            crate::claude_history::open(this, window, cx)
        }))
        .map(|root| crate::claude_actions::actions(root, cx))
        .on_action(
            cx.listener(|_, action: &claude::ShowExitDetails, window, cx| {
                // The answer doesn't matter: the dialog only shows the output.
                drop(
                    Dialog::info(action.title.clone())
                        .details(action.output.clone())
                        .primary(tr("OK"))
                        .show(window, cx),
                );
            }),
        )
        .when(has_chat, |root| {
            root.on_action(cx.listener(|this, _: &claude::Interrupt, window, cx| {
                if let Some(chat) = this.current_claude_chat(window, cx) {
                    let session = chat.read(cx).session().clone();
                    session.update(cx, |session, cx| session.interrupt(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &claude::OpenInTerminal, window, cx| {
                this.open_claude_in_terminal(window, cx)
            }))
            .on_action(cx.listener(|this, _: &claude::RenameSession, window, cx| {
                this.rename_claude_session(window, cx)
            }))
            .on_action(cx.listener(|this, _: &claude::CloseSession, window, cx| {
                if let Some(chat) = this.current_claude_chat(window, cx) {
                    this.close_claude_chat(chat, window, cx)
                }
            }))
        })
    }

    /// Every chat of the window: the editor's tabs of sessions.
    pub(crate) fn claude_chats(&self, _cx: &App) -> Vec<Entity<ClaudeChat>> {
        self.tabs
            .iter()
            .filter_map(|tab| tab.item.claude().cloned())
            .collect()
    }

    /// The chat of a session: its editor tab, if open.
    fn claude_chat(
        &self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        cx: &App,
    ) -> Option<Entity<ClaudeChat>> {
        self.claude_chats(cx)
            .into_iter()
            .find(|chat| chat.read(cx).session() == session)
    }

    /// The chat the session actions act on: the one with the focus; else the active tab's.
    fn current_claude_chat(&self, window: &Window, cx: &App) -> Option<Entity<ClaudeChat>> {
        let in_tabs = self.tabs.iter().filter_map(|tab| tab.item.claude());
        if let Some(chat) = in_tabs
            .clone()
            .find(|chat| chat.read(cx).contains_focus(window, cx))
        {
            return Some(chat.clone());
        }
        match self.active_item() {
            Some(TabItem::Claude(chat)) => Some(chat),
            _ => None,
        }
    }

    /// The chat is on the screen and the window is active: no notification about it is needed.
    /// Behind Automations it isn't on the screen.
    fn claude_chat_in_sight(&self, chat: &Entity<ClaudeChat>, window: &Window, cx: &App) -> bool {
        let _ = cx;
        window.is_window_active()
            && !self.flows_open
            && matches!(self.active_item(), Some(TabItem::Claude(active)) if &active == chat)
    }

    /// Whether the session's chat is on the screen (a session without a tab never is).
    fn claude_session_in_sight(
        &self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        window: &Window,
        cx: &App,
    ) -> bool {
        self.claude_chat(session, cx)
            .is_some_and(|chat| self.claude_chat_in_sight(&chat, window, cx))
    }

    /// ⌘Esc (part «Пульт Claude»): from the console — back to the last chat (else the editor);
    /// from anywhere else the console comes with the focus.
    fn toggle_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_flows(window, cx);
        if self.console_open && self.claude_console.read(cx).contains_focus(window, cx) {
            return self.back_from_console(window, cx);
        }
        self.show_console(window, cx);
    }

    /// The launchpad's Claude icon: the console shows, or goes when shown.
    fn toggle_claude_icon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Behind Automations: the console comes into sight as it was.
        if self.leave_flows(window, cx) && self.console_open {
            return self.show_console(window, cx);
        }
        if self.console_open {
            self.left_before_console = (false, false);
            self.hide_console(window, cx);
        } else {
            self.show_console(window, cx);
        }
    }

    /// The console in the left island, in place of the tree or the commit window, with the focus.
    fn show_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_flows(window, cx);
        if !self.console_open {
            self.left_before_console = (self.tree_open, self.commit_open);
            self.tree_open = false;
            self.commit_open = false;
            self.left_plugin = None;
            self.console_open = true;
            self.claude.update(cx, |store, cx| store.refresh_saved(cx));
        }
        let active_chat_session = match self.active_item() {
            Some(TabItem::Claude(chat)) => Some(chat.read(cx).session().entity_id()),
            _ => None,
        };
        self.claude_console.update(cx, |console, cx| {
            if let Some(session) = active_chat_session {
                console.select_live_session(session, cx);
            }
            console.focus(window, cx);
        });
        cx.notify();
    }

    /// The console goes; the tree or the commit window it replaced comes back.
    fn hide_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.claude_console.read(cx).contains_focus(window, cx);
        self.console_open = false;
        let (tree, commit) = self.left_before_console;
        self.tree_open = tree && self.file_tree.is_some();
        self.commit_open = commit && self.commit_panel.is_some();
        if focused {
            self.focus_active(window, cx);
        }
        self.revealed = None;
        self.reveal_active(cx);
        cx.notify();
    }

    /// ⌘Esc in the console: the chat whose tab was last active, else the editor.
    fn back_from_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self
            .claude_last_chat
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .and_then(|chat| {
                self.tabs
                    .iter()
                    .position(|tab| tab.item.claude() == Some(&chat))
            });
        match last {
            Some(index) => self.enter_chat_tab(index, window, cx),
            None => self.focus_active(window, cx),
        }
    }

    /// A chat's tab comes forward with the focus in its message field.
    fn enter_chat_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_claude_return();
        self.activate(index, window, cx);
        if let Some(TabItem::Claude(chat)) = self.active_item() {
            chat.read(cx).focus_composer(window, cx);
        }
    }

    /// The tab to go back to from a chat's tab: the active one, unless it is a chat itself.
    fn remember_claude_return(&mut self) {
        if let Some(item) = self.active_item().filter(|item| item.claude().is_none()) {
            self.claude_return = Some(item);
        }
    }

    /// "+", "New Session": a session in a new tab; while no agent is ready, the console says why.
    fn new_claude_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let started = self.claude.update(cx, |store, cx| store.new_session(cx));
        if started.is_none() {
            self.show_console(window, cx);
        }
    }

    /// Starts a new draft session for a specific agent ID (`"claude"`, `"gemini"`, …).
    fn new_agent_session(&mut self, agent_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let started = self.claude.update(cx, |store, cx| {
            store.new_session_for(Some(agent_id), None, cx)
        });
        if started.is_none() {
            self.show_console(window, cx);
        }
    }

    /// A notification's "Show", the status bar: the session's tab (opened when it has none).
    fn show_claude_session(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.claude.read(cx).session(id).cloned() else {
            return;
        };
        window.activate_window();
        self.open_claude_session(&session, window, cx);
    }

    /// A live session's chat in its tab, brought forward with the focus in the message field: a
    /// session without a tab (closed while it worked, or just added) gets one next to the active
    /// tab.
    fn open_claude_session(
        &mut self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ClaudeChat> {
        if let Some(chat) = self.claude_chat(session, cx)
            && let Some(index) = self
                .tabs
                .iter()
                .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.enter_chat_tab(index, window, cx);
            return chat;
        }
        let chat = self.new_claude_chat(session, window, cx);
        self.remember_claude_return();
        let subscriptions = vec![cx.observe(&chat, |_, _, cx| cx.notify())];
        self.insert_tab(
            TabItem::Claude(chat.clone()),
            subscriptions,
            None,
            window,
            cx,
        );
        chat.read(cx).focus_composer(window, cx);
        self.update_claude_context(cx);
        self.save_claude_sessions(cx);
        chat
    }

    /// The console's Open: a live session's tab; a saved one (unloaded, from the history) is
    /// resumed into a new tab, or the open one comes forward.
    fn open_session_ref(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            SessionRef::Live(session) => {
                self.open_claude_session(session, window, cx);
            }
            SessionRef::Saved(saved) => {
                let open = self
                    .claude
                    .read(cx)
                    .sessions()
                    .iter()
                    .find(|session| session.read(cx).session_id() == Some(saved.id.as_str()))
                    .cloned();
                match open {
                    Some(session) => {
                        self.open_claude_session(&session, window, cx);
                    }
                    // A new one comes into sight in a tab by itself
                    // ([`ClaudeStoreEvent::SessionAdded`]).
                    None => {
                        let resumed = self.claude.update(cx, |store, cx| store.resume(saved, cx));
                        if resumed.is_none() {
                            self.show_console(window, cx);
                        }
                    }
                }
            }
        }
    }

    /// The live session a console action acts on: a saved one is resumed first (into a tab).
    fn live_session_of(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<crate::claude_session::ClaudeSession>> {
        match target {
            SessionRef::Live(session) => Some(session.clone()),
            SessionRef::Saved(saved) => {
                let session = self.claude.update(cx, |store, cx| store.resume(saved, cx));
                if session.is_none() {
                    self.show_console(window, cx);
                }
                session
            }
        }
    }

    fn on_claude_event(
        &mut self,
        _: &Entity<ClaudeStore>,
        event: &ClaudeStoreEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ClaudeStoreEvent::SessionAdded(session) => {
                let chat = self.open_claude_session(session, window, cx);
                if let Some(mention) = self.claude_pending_mention.take() {
                    chat.update(cx, |chat, cx| chat.insert(&mention, window, cx));
                }
                if std::mem::take(&mut self.claude_keep_console_focus) {
                    self.refocus_console(window, cx);
                }
            }
            ClaudeStoreEvent::SessionRemoved(session) => {
                self.forget_claude_notifications(session.entity_id(), cx);
                let chat = self
                    .claude_chats(cx)
                    .into_iter()
                    .find(|chat| chat.read(cx).session() == session);
                if let Some(chat) = chat {
                    self.claude_chat_subscriptions
                        .retain(|(known, _)| *known != chat);
                    if let Some(index) = self
                        .tabs
                        .iter()
                        .position(|tab| tab.item.claude() == Some(&chat))
                    {
                        self.remove_tab_at(index, window, cx);
                    }
                }
            }
            ClaudeStoreEvent::Attention { session, request } => {
                let Some(pending) = session.read(cx).model().pending(request).cloned() else {
                    return;
                };
                let is_edit = matches!(pending.kind, flux_agent::PendingKind::Edit(_));
                if is_edit && crate::settings::claude(cx).diff_tabs {
                    crate::claude_diff::open(
                        self,
                        session.clone(),
                        request.clone(),
                        false,
                        window,
                        cx,
                    );
                }
                // A session without a tab (closed while it worked) asks too.
                if self.claude_session_in_sight(session, window, cx) {
                    return;
                }
                let title = session.read(cx).title();
                let body = match &pending.kind {
                    flux_agent::PendingKind::Questions(questions) => questions
                        .first()
                        .map(|question| question.question.clone())
                        .unwrap_or_default(),
                    flux_agent::PendingKind::Plan { .. } => String::new(),
                    _ => match &pending.description {
                        Some(description) => format!("{}: {description}", pending.display_name),
                        None => pending.display_name.clone(),
                    },
                };
                let body = if body.is_empty() {
                    title.to_string()
                } else {
                    format!("{title} · {body}")
                };
                // A plugin's card (API 0.5) names what it asks: "Reply in «Backend · team»".
                let card_title = session
                    .read(cx)
                    .plugin_tools()
                    .card(&pending.id)
                    .map(|(_, card)| card.title.clone())
                    .filter(|title| !title.trim().is_empty());
                let agent_name = session.read(cx).descriptor().name.clone();
                let (heading, body) = match card_title {
                    Some(card_title) => {
                        let body = match &pending.description {
                            Some(description) => format!("{title} · {description}"),
                            None => title.to_string(),
                        };
                        (SharedString::from(card_title), body)
                    }
                    None => (
                        claude::attention_title_for(&agent_name, &pending.kind).into(),
                        body,
                    ),
                };
                let mut notification = Notification::info(heading)
                    .body(body)
                    .action(tr("Open chat"), claude::ShowSession(session.entity_id()))
                    .action(tr("Configure"), claude::OpenSettings)
                    .group(NotificationGroup::Claude);
                // Claude waits until the user answers: the card waits too.
                notification.sticky = true;
                let id = self
                    .notification_center
                    .update(cx, |center, cx| center.notify(notification, cx));
                self.claude_attention
                    .insert((session.entity_id(), request.clone()), id);
            }
            ClaudeStoreEvent::Resolved { session, request } => {
                if let Some(id) = self
                    .claude_attention
                    .remove(&(session.entity_id(), request.clone()))
                {
                    self.notification_center
                        .update(cx, |center, cx| center.expire(id, cx));
                }
            }
            ClaudeStoreEvent::Finished { session, is_error } => {
                // Attach LSP error count for files edited during the finished turn.
                let changed: Vec<PathBuf> = {
                    let s = session.read(cx);
                    s.model()
                        .entries
                        .iter()
                        .rev()
                        .find(|e| matches!(e.kind, flux_agent::EntryKind::TurnEnd(_)))
                        .map(|e| {
                            s.model()
                                .turn_changes(e.id)
                                .into_iter()
                                .map(|c| c.path)
                                .collect()
                        })
                        .unwrap_or_default()
                };
                if !changed.is_empty()
                    && let Some(errors) =
                        crate::claude_tools::count_errors_in_files(self, &changed, cx)
                {
                    session.update(cx, |s, cx| s.set_last_turn_lsp_errors(errors, cx));
                }
                if self.claude_session_in_sight(session, window, cx) {
                    let id = session.entity_id();
                    self.claude.update(cx, |store, cx| store.mark_seen(id, cx));
                    return;
                }
                let (title, agent_name) = {
                    let s = session.read(cx);
                    (s.title(), s.descriptor().name.clone())
                };
                let notification = if *is_error {
                    Notification::warning(trf(
                        "{0} stopped with an error: {1}",
                        &[&agent_name, &title],
                    ))
                    .transient()
                } else {
                    Notification::success(trf("{0} finished: {1}", &[&agent_name, &title]))
                }
                .action(tr("Open chat"), claude::ShowSession(session.entity_id()))
                .group(NotificationGroup::Claude);
                self.notify(notification, cx);
            }
            ClaudeStoreEvent::Failed {
                session,
                code,
                stderr,
            } => {
                if self.claude_session_in_sight(session, window, cx) {
                    return;
                }
                let (session_title, agent_name) = {
                    let s = session.read(cx);
                    (s.title(), s.descriptor().name.clone())
                };
                let title = trf("{0} stopped: {1}", &[&agent_name, &session_title]);
                let body = stderr.last().cloned().unwrap_or_else(|| match code {
                    Some(code) => trf("The process exited with code {0}.", &[code]),
                    None => tr("The process ended unexpectedly.").to_string(),
                });
                let mut notification = Notification::error(title.clone())
                    .body(body)
                    .group(NotificationGroup::Claude);
                if stderr.len() > 1 {
                    notification = notification.action(
                        tr("Details"),
                        claude::ShowExitDetails {
                            title,
                            output: stderr.join("\n"),
                        },
                    );
                }
                notification =
                    notification.action(tr("Open chat"), claude::ShowSession(session.entity_id()));
                self.notify(notification, cx);
            }
            ClaudeStoreEvent::FilesChanged(paths) => self.sync_documents(Some(paths.clone()), cx),
            ClaudeStoreEvent::Changed => cx.notify(),
            ClaudeStoreEvent::ToolCall {
                session,
                request,
                tool,
                input,
            } => {
                let output = crate::claude_tools::call(self, tool, input, window, cx);
                let session = session.downgrade();
                let request = request.clone();
                cx.spawn(async move |_, cx| {
                    let output = output.await;
                    session
                        .update(cx, |session, cx| session.answer_tool(&request, output, cx))
                        .ok();
                })
                .detach();
            }
            ClaudeStoreEvent::EditHook {
                session,
                request,
                path,
            } => {
                let problems = crate::claude_tools::after_edit(self, path, cx);
                let session = session.downgrade();
                let request = request.clone();
                cx.spawn(async move |_, cx| {
                    let problems = problems.await;
                    session
                        .update(cx, |session, cx| {
                            session.answer_edit_hook(&request, problems, cx)
                        })
                        .ok();
                })
                .detach();
            }
            ClaudeStoreEvent::SessionRestored {
                session,
                place: _,
                active,
            } => self.restore_claude_chat(session, *active, window, cx),
        }
        // Sessions came, went or got their ids: the next start reopens them.
        self.save_claude_sessions(cx);
    }

    /// The chat of a session of the window, subscribed to.
    fn new_claude_chat(
        &mut self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ClaudeChat> {
        let chat = cx.new(|cx| ClaudeChat::new(session.clone(), window, cx));
        let subscription = cx.subscribe_in(&chat, window, Self::on_claude_chat_event);
        self.claude_chat_subscriptions
            .push((chat.clone(), subscription));
        chat
    }

    /// A session open when the project last closed: its chat goes back to its editor tab without
    /// coming into sight (it starts its process once it is shown).
    fn restore_claude_chat(
        &mut self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = self.new_claude_chat(session, window, cx);
        let subscriptions = vec![cx.observe(&chat, |_, _, cx| cx.notify())];
        let item = TabItem::Claude(chat);
        // The only tab is shown at once; otherwise the active tab of a context coming back
        // (part 10.3). A chat whose history loads for seconds (ChatGPT) may come after the user
        // opened Automations: they stay.
        let first = self.tabs.is_empty();
        self.tabs.push(Tab {
            item,
            _subscriptions: subscriptions,
        });
        if first {
            self.notice = None;
        }
        if first || active {
            self.activate_unless_flows(self.tabs.len() - 1, window, cx);
        }
        self.update_claude_context(cx);
        cx.notify();
    }

    /// The window's open sessions of the project — the chats in the editor's tabs — for the next
    /// start (Settings → Claude Code → "Reopen sessions with the project"); written only when they
    /// changed. The console keeps the rest of "Now" itself.
    fn save_claude_sessions(&mut self, cx: &mut Context<Self>) {
        use crate::claude_history::{OpenSessions, SessionPlace};
        let Some(root) = self.claude.read(cx).root().map(Path::to_path_buf) else {
            return;
        };
        // A session of another project (the root changed while it ran) or a background automation
        // session isn't persisted into the project's interactive tabs.
        let id_of = |chat: &Entity<ClaudeChat>, cx: &App| {
            let session = chat.read(cx).session().read(cx);
            (!session.is_flow() && session.model().info.cwd == root)
                .then(|| session.session_id().map(str::to_string))
                .flatten()
        };
        let mut open = OpenSessions::default();
        for chat in self.tabs.iter().filter_map(|tab| tab.item.claude()) {
            if let Some(id) = id_of(chat, cx) {
                let agent_id = chat
                    .read(cx)
                    .session()
                    .read(cx)
                    .agent_id()
                    .as_str()
                    .to_string();
                open.agents.insert(id.clone(), agent_id);
                open.sessions.push((id, SessionPlace::Editor));
            }
        }
        self.claude.update(cx, |store, _| store.persist(open));
    }

    /// A session goes: the cards that ask about it expire.
    fn forget_claude_notifications(&mut self, session: EntityId, cx: &mut Context<Self>) {
        let ids: Vec<_> = self
            .claude_attention
            .iter()
            .filter(|((owner, _), _)| *owner == session)
            .map(|(key, id)| (key.clone(), *id))
            .collect();
        for (key, id) in ids {
            self.claude_attention.remove(&key);
            self.notification_center
                .update(cx, |center, cx| center.expire(id, cx));
        }
    }

    fn on_claude_chat_event(
        &mut self,
        chat: &Entity<ClaudeChat>,
        event: &ClaudeChatEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ClaudeChatEvent::OpenProposal(request) => {
                let session = chat.read(cx).session().clone();
                crate::claude_diff::open(self, session, request.clone(), true, window, cx);
            }
            ClaudeChatEvent::OpenLocation(location) => {
                self.open_location(location.clone(), true, window, cx)
            }
            ClaudeChatEvent::PreviewImages { pictures, index } => {
                crate::image_popup::open(self, pictures.clone(), *index, window, cx)
            }
            ClaudeChatEvent::OpenImage(source) => self.open_image(source.clone(), true, window, cx),
            ClaudeChatEvent::OpenCompare { path, left, right } => {
                let repo = self.git.read(cx).repo_index(path).unwrap_or(0);
                self.open_compare(path.clone(), repo, left.clone(), right.clone(), window, cx)
            }
            ClaudeChatEvent::Notify(notification) => self.notify(
                notification
                    .clone()
                    .group(crate::notification_center::NotificationGroup::Claude),
                cx,
            ),
            ClaudeChatEvent::SwitchAgent(agent_id) => {
                let session = chat.read(cx).session().clone();
                let switched = self.claude.update(cx, |store, cx| {
                    store.switch_draft_agent(&session, agent_id, cx)
                });
                if switched {
                    cx.notify();
                }
            }
        }
    }

    fn on_claude_console_event(
        &mut self,
        console: &Entity<ClaudeConsole>,
        event: &ClaudeConsoleEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Review and Rollback act on the last turn: a conversation not in memory (restored and
        // not shown yet, or let go out of sight) is read first.
        if let ClaudeConsoleEvent::Review(session) | ClaudeConsoleEvent::Rollback(session) = event
            && !session.read(cx).has_history()
        {
            let read = session.update(cx, |session, cx| session.when_loaded(cx));
            let (console, event) = (console.clone(), event.clone());
            cx.spawn_in(window, async move |this, cx| {
                if read.await.is_ok() {
                    this.update_in(cx, |this, window, cx| {
                        this.on_claude_console_event(&console, &event, window, cx)
                    })
                    .ok();
                }
            })
            .detach();
            return;
        }
        match event {
            ClaudeConsoleEvent::NewSession => self.new_claude_session(window, cx),
            ClaudeConsoleEvent::Open(target) => self.open_session_ref(target, window, cx),
            ClaudeConsoleEvent::Show(target) => {
                // A saved session resumes later ([`ClaudeStoreEvent::SessionAdded`]).
                self.claude_keep_console_focus = matches!(target, SessionRef::Saved(_));
                self.open_session_ref(target, window, cx);
                self.refocus_console(window, cx);
            }
            ClaudeConsoleEvent::Close(target) => self.close_from_console(target, window, cx),
            ClaudeConsoleEvent::Rename(target) => {
                if let Some(session) = self.live_session_of(target, window, cx) {
                    self.rename_session(session, window, cx);
                }
            }
            ClaudeConsoleEvent::OpenInTerminal(target) => match target {
                SessionRef::Live(session) => self.session_in_terminal(session.clone(), window, cx),
                SessionRef::Saved(saved) => {
                    // The session's own agent resumes it, not the default one.
                    let agent_id = saved.agent_id.as_str();
                    let store = self.claude.read(cx);
                    let found = store
                        .agent_state(agent_id)
                        .is_some_and(|state| state.cli.executable().is_some());
                    if let Some(factory) =
                        crate::agent_registry::factory(agent_id, cx).filter(|_| found)
                    {
                        let cwd = store.root().map(Path::to_path_buf).unwrap_or_default();
                        let settings = crate::agent_registry::agent_settings(agent_id, cx);
                        if let Some(cmd) =
                            factory.terminal_resume_command(&settings, &cwd, Some(&saved.id))
                        {
                            self.claude_in_terminal(
                                factory,
                                claude::format_terminal_command(&cmd),
                                window,
                                cx,
                            );
                        }
                    }
                }
            },
            ClaudeConsoleEvent::Stop(session) => {
                session.update(cx, |session, cx| session.interrupt(cx));
            }
            ClaudeConsoleEvent::Archive(target) => self.archive_session(target, window, cx),
            ClaudeConsoleEvent::Review(session) => {
                if let Some((chat, turn)) = self.last_turn_of(session, window, cx) {
                    chat.update(cx, |chat, cx| chat.review_turn(turn, None, window, cx));
                }
            }
            ClaudeConsoleEvent::Rollback(session) => {
                if let Some((chat, turn)) = self.last_turn_of(session, window, cx) {
                    chat.update(cx, |chat, cx| chat.rollback_turn(turn, None, window, cx));
                }
            }
            ClaudeConsoleEvent::Dismiss => self.focus_active(window, cx),
        }
    }

    /// The chat of a session (its tab opened when it has none) and the end of its last turn: the
    /// console's Review and Rollback act on it as the "Done" card does.
    fn last_turn_of(
        &mut self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<ClaudeChat>, flux_agent::EntryId)> {
        let turn = session
            .read(cx)
            .model()
            .entries
            .iter()
            .rev()
            .find(|entry| matches!(entry.kind, flux_agent::EntryKind::TurnEnd(_)))
            .map(|entry| entry.id)?;
        let chat = match self.claude_chat(session, cx) {
            Some(chat) => chat,
            None => self.open_claude_session(session, window, cx),
        };
        Some((chat, turn))
    }

    /// The console's "Archive": out of "Now" into the archive. A live session is unloaded first —
    /// its tab closes, its process stops (asked when Claude works).
    fn archive_session(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = match target {
            SessionRef::Saved(saved) => {
                let id = saved.id.clone();
                return self.claude.update(cx, |store, cx| store.archive(&id, cx));
            }
            SessionRef::Live(session) => session.clone(),
        };
        if !ClaudeStore::keeps_running(session.read(cx)) {
            return self.unload_and_archive(&session, window, cx);
        }
        let (title, agent_name) = {
            let s = session.read(cx);
            (s.title(), s.descriptor().name.clone())
        };
        let answer = Dialog::warning(trf("Archive “{0}”?", &[&title]))
            .message(trf(
                "{0} is working in this session. Archiving it stops {0}. Its changes stay.",
                &[&agent_name],
            ))
            .danger(tr("Stop and Archive"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update_in(cx, |this, window, cx| {
                    this.unload_and_archive(&session, window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The console's Close: the session leaves "Now" for the history; a live one ends (asked when
    /// Claude works) and its tab closes.
    fn close_from_console(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = match target {
            SessionRef::Saved(_) => {
                return self
                    .claude
                    .update(cx, |store, cx| store.close_from_console(target, cx));
            }
            SessionRef::Live(session) => session.clone(),
        };
        if !ClaudeStore::keeps_running(session.read(cx)) {
            return self.end_from_console(&session, window, cx);
        }
        let (title, agent_name) = {
            let s = session.read(cx);
            (s.title(), s.descriptor().name.clone())
        };
        let answer = Dialog::warning(trf("Stop “{0}”?", &[&title]))
            .message(trf(
                "{0} is working in this session. Closing it stops {0}. Its changes stay.",
                &[&agent_name],
            ))
            .danger(tr("Stop and Close"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update_in(cx, |this, window, cx| {
                    this.end_from_console(&session, window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    fn end_from_console(
        &mut self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(chat) = self.claude_chat(session, cx) {
            self.drop_claude_chat(&chat, window, cx);
        }
        let target = SessionRef::Live(session.clone());
        self.claude
            .update(cx, |store, cx| store.close_from_console(&target, cx));
        self.save_claude_sessions(cx);
    }

    /// The keyboard back to the console (a click there showed a session's tab).
    fn refocus_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.console_open {
            self.claude_console
                .update(cx, |console, cx| console.focus(window, cx));
        }
    }

    fn unload_and_archive(
        &mut self,
        session: &Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = session.read(cx).session_id().map(str::to_string);
        if let Some(chat) = self.claude_chat(session, cx) {
            self.drop_claude_chat(&chat, window, cx);
        }
        self.claude.update(cx, |store, cx| {
            store.unload(session, cx);
            if let Some(id) = &id {
                store.archive(id, cx);
            }
        });
        self.save_claude_sessions(cx);
    }

    // --- The editor and the chats ---

    /// What the chats mention along with a message: the file and the selected lines of the
    /// document last active in the editor (while a chat tab is active, the one before it).
    fn claude_editor_context(&self, cx: &App) -> Option<EditorContext> {
        let editor = self.claude_last_editor.as_ref()?.upgrade()?;
        if !self
            .tabs
            .iter()
            .any(|tab| tab.item.editor() == Some(&editor))
        {
            return None;
        }
        self.editor_context_of(&editor, cx)
    }

    fn editor_context_of(&self, editor: &Entity<Editor>, cx: &App) -> Option<EditorContext> {
        let editor = editor.read(cx);
        let path = editor.document.path()?;
        let relative = self
            .root
            .as_deref()
            .and_then(|root| path.strip_prefix(root).ok())
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        let selection = editor.document.selection().primary();
        let (start, end) = (selection.from(), selection.to());
        let lines = (start != end).then(|| {
            let text = editor.document.text();
            let first = text.char_to_line(start) + 1;
            // A selection that ends at the start of a line doesn't take that line.
            let last = text.char_to_line(end.saturating_sub(1).max(start)) + 1;
            (first, last)
        });
        Some(EditorContext {
            path: relative,
            lines,
        })
    }

    /// The active tab changed or a document's selection moved: every chat's message field shows
    /// the file and lines it will mention (when sharing the selection is on).
    fn update_claude_context(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.active_editor() {
            self.claude_last_editor = Some(editor.downgrade());
        }
        let context = crate::settings::claude(cx)
            .share_selection
            .then(|| self.claude_editor_context(cx))
            .flatten();
        for chat in self.claude_chats(cx) {
            let composer = chat.read(cx).composer().clone();
            let context = context.clone();
            composer.update(cx, |composer, cx| composer.set_editor_context(context, cx));
        }
    }

    /// ⌥⌘K: the active document's file and selected lines go into a chat's message as a mention
    /// (`@src/main.rs#L10-20`): the current chat, else the last one, else one in a tab; without
    /// any, a new session takes it once it starts.
    fn add_selection_to_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(context) = self.editor_context_of(&editor, cx) else {
            return;
        };
        let mention = format!("{} ", claude::mention(&context.path, context.lines));
        self.insert_into_chat(mention, window, cx);
    }

    /// Mentions (`@src/main.rs`, `@src/ui/`) go into the message of the current chat (else the
    /// last one, else one in a tab), which comes into sight; without any chat, a new session takes
    /// them once it starts. "Send to Claude" of the tree and the tabs, dropped files.
    pub(crate) fn send_mentions_to_claude(
        &mut self,
        mentions: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if mentions.is_empty() {
            return;
        }
        let text = mentions.join(" ") + " ";
        self.insert_into_chat(text, window, cx);
    }

    /// Text for a chat's message (mentions): the current chat, else the one last active, else any
    /// in the tabs, which comes forward; without any chat, a new session takes it once it starts
    /// (the console says why when `claude` isn't ready).
    fn insert_into_chat(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self
            .current_claude_chat(window, cx)
            .or_else(|| {
                self.claude_last_chat
                    .as_ref()
                    .and_then(WeakEntity::upgrade)
                    .filter(|chat| self.tabs.iter().any(|tab| tab.item.claude() == Some(chat)))
            })
            .or_else(|| self.tabs.iter().find_map(|tab| tab.item.claude().cloned()));
        let Some(chat) = chat else {
            if self.claude.read(cx).is_ready(cx) {
                self.claude_pending_mention = Some(text);
            }
            return self.new_claude_session(window, cx);
        };
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.remember_claude_return();
            self.activate(index, window, cx);
        }
        chat.update(cx, |chat, cx| chat.insert(&text, window, cx));
    }

    /// Starts a new session with `agent_id` and puts the editor's selection (or file) mention into
    /// its prompt ("Run in <Agent>…").
    pub(crate) fn send_selection_to_agent(
        &mut self,
        agent_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(context) = self.editor_context_of(&editor, cx) else {
            return;
        };
        let mention = format!("{} ", claude::mention(&context.path, context.lines));
        self.claude_pending_mention = Some(mention);
        self.new_agent_session(agent_id, window, cx);
    }

    /// A ready request (Explain, Fix…) in a new session: its chat comes into sight in a tab and the
    /// request goes at once; while `claude` isn't ready, the console says why.
    pub(crate) fn ask_claude(
        &mut self,
        input: flux_agent::UserInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<crate::claude_session::ClaudeSession>> {
        let session = self.claude.update(cx, |store, cx| store.new_session(cx));
        match &session {
            Some(session) => session.update(cx, |session, cx| session.send(input, cx)),
            None => self.show_console(window, cx),
        }
        session
    }

    /// A new terminal in `dir` (Open In ▸ Terminal of the editor's menu).
    pub(crate) fn open_terminal_in(
        &mut self,
        dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        match crate::terminal_group::TerminalGroup::spawn(Some(dir), root, window, cx) {
            Ok(group) => {
                self.terminal_open = true;
                self.git_open = false;
                self.terminal_panel
                    .update(cx, |panel, cx| panel.add_group(group, None, window, cx));
                cx.notify();
            }
            Err(err) => self.show_message(trf("Couldn't start the shell: {0}", &[&err]).into(), cx),
        }
    }

    // --- Moving chats ---

    /// A chat's tab dropped on the tab strip: it moves along it where the marker shows.
    fn drop_claude(
        &mut self,
        chat: Entity<ClaudeChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.take_tab_drop();
        if let Some(from) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.move_tab(from, index, window, cx);
        }
    }

    // --- Sessions ---

    /// Closing a chat's tab (its ×, middle click, Close Session) drops the view, not the session
    /// (part «Пульт Claude»): one that works, waits for the user or runs a background task goes on
    /// in the console; an idle one is unloaded — its process stops, opening it resumes it.
    fn close_claude_chat(
        &mut self,
        chat: Entity<ClaudeChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = chat.read(cx).session().clone();
        self.drop_claude_chat(&chat, window, cx);
        if !ClaudeStore::keeps_running(session.read(cx)) {
            self.claude
                .update(cx, |store, cx| store.unload(&session, cx));
        }
        self.save_claude_sessions(cx);
    }

    /// A chat's tab and view go; its session stays.
    fn drop_claude_chat(
        &mut self,
        chat: &Entity<ClaudeChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.claude_chat_subscriptions
            .retain(|(known, _)| known != chat);
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(chat))
        {
            self.remove_tab_at(index, window, cx);
        }
    }

    /// Closing a chat's tab: as closing the chat.
    fn close_claude_tab(
        &mut self,
        chat: Entity<ClaudeChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_claude_chat(chat, window, cx)
    }

    /// Rename…: the session's title, as `/rename` sets it.
    fn rename_claude_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.current_claude_chat(window, cx) else {
            return;
        };
        let session = chat.read(cx).session().clone();
        self.rename_session(session, window, cx);
    }

    /// The Rename dialog for a session (the chat's, the console's F2).
    fn rename_session(
        &mut self,
        session: Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let old = session.read(cx).title().to_string();
        self.toggle_dialog(window, cx, move |window, cx| {
            crate::input_dialog::InputDialog::new(
                tr("Rename Session"),
                tr("Session name"),
                window,
                cx,
            )
            .text(&old, cx)
            .confirm_label(tr("Rename"))
            .validate(
                |name, _, _| {
                    if name.trim().is_empty() {
                        Err(tr("Enter a name").into())
                    } else {
                        Ok(())
                    }
                },
                cx,
            )
            .on_confirm(move |name, _, _, cx| {
                session.update(cx, |session, cx| session.rename(name, cx));
            })
        });
    }

    /// "Open in Terminal": the session goes on in the terminal CLI (`claude --resume <id>`) for
    /// what only the terminal does; its process here stops (writing in the chat resumes it).
    fn open_claude_in_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.current_claude_chat(window, cx) else {
            return;
        };
        let session = chat.read(cx).session().clone();
        self.session_in_terminal(session, window, cx);
    }

    /// A session goes on in the terminal CLI; its process here stops.
    fn session_in_terminal(
        &mut self,
        session: Entity<crate::claude_session::ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (factory, cwd, id) = {
            let session = session.read(cx);
            (
                session.factory().clone(),
                session.model().info.cwd.clone(),
                session.session_id().map(str::to_string),
            )
        };
        let agent_id = factory.descriptor().id.as_str();
        let found = self
            .claude
            .read(cx)
            .agent_state(agent_id)
            .is_some_and(|state| state.cli.executable().is_some());
        if !found {
            return;
        }
        let settings = crate::agent_registry::agent_settings(agent_id, cx);
        let Some(cmd) = factory.terminal_resume_command(&settings, &cwd, id.as_deref()) else {
            return;
        };
        session.update(cx, |session, cx| {
            session.shutdown();
            cx.notify();
        });
        self.claude.update(cx, |_, cx| cx.notify());
        let command = claude::format_terminal_command(&cmd);
        self.claude_in_terminal(factory, command, window, cx);
    }

    /// "Sign In": `claude auth login` in a new terminal (it opens the browser); Flux checks the
    /// sign-in until it is there.
    fn claude_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.claude.read(cx).cli().executable().is_none() {
            return self.claude.update(cx, |store, cx| store.check(cx));
        }
        let factory = self.claude.read(cx).factory().clone();
        let settings = crate::agent_registry::agent_settings(factory.descriptor().id.as_str(), cx);
        let Some(cmd) = factory.login_command(&settings) else {
            return self.claude.update(cx, |store, cx| store.check(cx));
        };
        let agent_name = factory.descriptor().name.clone();
        let command = claude::format_terminal_command(&cmd);
        let this = cx.weak_entity();
        let handle = window.window_handle();
        // Part «Флаг страны»: signing in talks to the agent's backend too.
        crate::region_guard::when_allowed_for(
            factory.descriptor().id.as_str(),
            cx,
            move |outcome, cx| {
                handle
                    .update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| match outcome {
                            Ok(()) => {
                                this.type_in_terminal(command, true, window, cx);
                                this.claude.update(cx, |store, cx| store.watch_sign_in(cx));
                            }
                            Err(refusal) => this.notify(
                                crate::region_guard::notification_for(&agent_name, &refusal),
                                cx,
                            ),
                        })
                    })
                    .ok();
            },
        );
    }

    /// Runs a session's terminal CLI once the country check of its agent (`factory`) allows it
    /// (part «Флаг страны»); blocked — a notification says why.
    fn claude_in_terminal(
        &mut self,
        factory: std::sync::Arc<dyn flux_agent::AgentFactory>,
        command: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let agent_name = factory.descriptor().name.clone();
        let this = cx.weak_entity();
        let handle = window.window_handle();
        crate::region_guard::when_allowed_for(
            factory.descriptor().id.as_str(),
            cx,
            move |outcome, cx| {
                handle
                    .update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| match outcome {
                            Ok(()) => this.type_in_terminal(command, true, window, cx),
                            Err(refusal) => this.notify(
                                crate::region_guard::notification_for(&agent_name, &refusal),
                                cx,
                            ),
                        })
                    })
                    .ok();
            },
        );
    }

    /// A new terminal in the panel with `text` typed at its prompt (`run` — and run).
    fn type_in_terminal(
        &mut self,
        text: String,
        run: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminal_open = true;
        self.git_open = false;
        self.terminal_panel.update(cx, |panel, cx| {
            panel.new_terminal_typing(text, run, window, cx)
        });
        cx.notify();
    }

    // --- Drawing ---

    /// An agent chat in the editor's tabs: its agent glyph, title (or "New session [Agent]" for
    /// a draft), status dot, and close button.
    fn render_claude_tab(
        &self,
        index: usize,
        chat: &Entity<ClaudeChat>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let session_entity = chat.read(cx).session().clone();
        let session = session_entity.read(cx);
        let desc = session.descriptor().clone();
        let is_draft = session.is_draft();
        let title: SharedString = if is_draft {
            tr("New session").into()
        } else {
            session.title()
        };
        let glance = crate::claude_status::glance(session.model());
        let finished = self.claude.read(cx).finished_at(session_entity.entity_id());
        let status_tooltip = crate::claude_status::tooltip(session_entity.clone(), finished, true);
        let tab_tooltip = crate::claude_status::tooltip(session_entity.clone(), finished, false);
        let close = close_button(TabItem::Claude(chat.clone()), active, None, cx);
        let dragged = DraggedClaudeChat {
            chat: chat.clone(),
            title: title.clone(),
        };
        let (activate, middle_close) = (chat.clone(), chat.clone());
        let draft_badge = is_draft.then(|| {
            let brand = crate::icons::agent_brand_color(&desc, ui);
            let tint = if matches!(desc.icon, flux_agent::AgentIcon::ChatGpt) {
                0.10
            } else {
                0.16
            };
            div()
                .flex_none()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(RADIUS_SM))
                .bg(UiColors::tint(brand, tint))
                .text_size(px(theme::TEXT_XS))
                .text_color(brand)
                .child(desc.name.clone())
        });
        // The session's status (part 10.2): what works or waits; a click shows it in the chat.
        let status = (!is_draft).then(|| {
            let chat = chat.clone();
            let target = glance.target;
            div()
                .id(("tab-claude-status", chat.entity_id()))
                .flex_none()
                .child(crate::claude_status::glyph(
                    &glance,
                    false,
                    ("tab-claude-dot", chat.entity_id()),
                    ui,
                ))
                .tooltip(status_tooltip)
                .when_some(target, |status, target| {
                    status.cursor_pointer().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let index = this
                                .tabs
                                .iter()
                                .position(|tab| tab.item.claude() == Some(&chat));
                            if let Some(index) = index {
                                this.activate(index, window, cx);
                            }
                            chat.update(cx, |chat, cx| chat.reveal_activity(target, window, cx));
                        }),
                    )
                })
        });
        tab_shell(chat.entity_id(), active, ui)
            .tooltip(tab_tooltip)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    let index = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.claude() == Some(&activate));
                    if let Some(index) = index {
                        this.activate(index, window, cx);
                    }
                }),
            )
            // A double click renames the session (as "Rename…" in its menu).
            .on_click(|event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    window.dispatch_action(Box::new(claude::RenameSession), cx)
                }
            })
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_claude_chat(middle_close.clone(), window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(if active {
                crate::icons::agent_brand_icon(&desc, 14., ui)
            } else {
                div()
                    .flex_none()
                    .opacity(0.7)
                    .child(crate::icons::agent_brand_icon(&desc, 14., ui))
                    .into_any_element()
            })
            .child(label(&title))
            .children(draft_badge)
            .children(status)
            .child(close)
    }

    /// The status bar's agent item: active chat's agent (or waiting/working/default agent) with
    /// icon, name, and subscription limits inline; state and context stay in the tooltip.
    fn render_claude_status(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if !claude::enabled(cx) {
            return None;
        }
        let ui = Theme::ui(cx);
        let store = self.claude.read(cx);
        let active_chat_session = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.item.claude())
            .map(|chat| chat.read(cx).session().clone());
        let focus_session = active_chat_session
            .or_else(|| {
                store
                    .sessions()
                    .iter()
                    .find(|session| {
                        session.read(cx).model().status == flux_agent::Status::WaitingForUser
                    })
                    .cloned()
            })
            .or_else(|| {
                store
                    .sessions()
                    .iter()
                    .find(|session| session.read(cx).model().is_working())
                    .cloned()
            });
        let desc = focus_session
            .as_ref()
            .map(|s| s.read(cx).descriptor().clone())
            .unwrap_or_else(|| {
                crate::agent_registry::default_factory(cx)
                    .descriptor()
                    .clone()
            });
        let agent_id = desc.id.as_str().to_string();
        let show_limits = agent_id != "claude" || crate::settings::claude(cx).show_limits;
        let limits = claude::limits_for(&agent_id, cx)
            .filter(|_| show_limits)
            .cloned();
        let (state_label, context_pct) = if let Some(session) = &focus_session {
            let s = session.read(cx);
            let model = s.model();
            let st = match model.status {
                flux_agent::Status::WaitingForUser => Some(tr("Waiting for you")),
                flux_agent::Status::Working { .. } | flux_agent::Status::Starting => {
                    Some(tr("Working…"))
                }
                flux_agent::Status::Idle if !model.entries.is_empty() => Some(tr("Done")),
                _ => None,
            };
            let ctx = model
                .context
                .filter(|_| s.capabilities().context_usage)
                .map(|u| (u.fraction() * 100.).round() as u32);
            (st, ctx)
        } else {
            let st = match store.activity(cx) {
                claude::Activity::Working => Some(tr("Working…")),
                claude::Activity::Waiting => Some(tr("Waiting for you")),
                _ => None,
            };
            (st, None)
        };
        if focus_session.is_none() && state_label.is_none() && limits.is_none() {
            return None;
        }
        let target = focus_session.as_ref().map(|s| s.entity_id()).or_else(|| {
            store
                .sessions()
                .iter()
                .find(|session| {
                    session.read(cx).model().status == flux_agent::Status::WaitingForUser
                })
                .or_else(|| {
                    store
                        .sessions()
                        .iter()
                        .find(|session| session.read(cx).model().is_working())
                })
                .map(|session| session.entity_id())
        });
        let now = std::time::SystemTime::now();
        let level_color = |utilization: f32| match claude::limit_level(utilization) {
            claude::LimitLevel::Normal => ui.text_muted,
            claude::LimitLevel::Warning => ui.warning,
            claude::LimitLevel::Critical => ui.error,
        };
        let mut tooltip = desc.full_name.clone();
        if let Some(label) = state_label {
            tooltip.push_str(" — ");
            tooltip.push_str(label);
        }
        if let Some(pct) = context_pct {
            tooltip.push('\n');
            tooltip.push_str(&trf("Context {0}%", &[&pct]));
        }
        let mut windows: Vec<AnyElement> = Vec::new();
        if let Some(limits) = &limits {
            for (short, long, window) in [
                (tr("5h"), tr("5-hour limit"), limits.five_hour),
                (tr("7d"), tr("Weekly limit"), limits.seven_day),
            ] {
                let Some(window) = window else {
                    continue;
                };
                tooltip.push('\n');
                tooltip.push_str(&trf(
                    "{0}: {1}%, resets {2}",
                    &[
                        &long,
                        &claude::percent(window.utilization),
                        &claude::resets_in(window.resets_at, now),
                    ],
                ));
                let percent = format!("{}%", claude::percent(window.utilization));
                windows.push(
                    div()
                        .id(short)
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_color(ui.dim).child(format!("· {short}")))
                        .child(
                            div()
                                .child(crate::motion::Appear::fade().apply(
                                    SharedString::from(percent.clone()),
                                    div().child(percent),
                                ))
                                .with_transition(
                                    "color",
                                    level_color(window.utilization),
                                    crate::motion::FADE,
                                    |percent, color| percent.text_color(color),
                                ),
                        )
                        .into_any_element(),
                );
            }
        }
        Some(
            div().flex_none().pr_1().child(
                div()
                    .id("status-claude")
                    .h(px(20.))
                    .px_1p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(theme::TEXT_SM))
                    .hover(move |style| style.bg(ui.hover))
                    .tooltip(ui::tooltip(tooltip, None))
                    .on_click(move |_, window, cx| match target {
                        Some(id) => window.dispatch_action(Box::new(claude::ShowSession(id)), cx),
                        None => window.dispatch_action(Box::new(claude::ToggleClaude), cx),
                    })
                    .child(crate::icons::agent_brand_icon(&desc, 13., ui))
                    .child(div().text_color(ui.foreground).child(desc.name))
                    .children(windows),
            ),
        )
    }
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
