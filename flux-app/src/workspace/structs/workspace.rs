use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    Entity, EntityId, FocusHandle, SharedString, Subscription, Task, WeakEntity, WindowBounds,
};

use crate::agents::AgentStore;
use crate::agents::chat::AgentChat;
use crate::agents::console::AgentConsole;
use crate::base::components as ui;
use crate::base::notification_center::NotificationCenter;
use crate::editor::Editor;
use crate::editor::find_bar::FindBar;
use crate::editor::lsp::LspStore;
use crate::editor::problems::ProblemsPanel;
use crate::frame::notifications_panel::NotificationsPanel;
use crate::git::GitStore;
use crate::plugins::{PluginStore, ToolKey};
use crate::project::state::ProjectState;
use crate::search::project_search::ProjectSearch;
use crate::terminal::TerminalPanel;
#[cfg(doc)]
use crate::workspace::ModalKind;
use crate::workspace::structs::debug_tool::DebugTool;
use crate::workspace::structs::run_tool::RunTool;
use crate::workspace::{
    AreaViews, BottomTool, CommitPanelHandle, GitWindowHandle, Home, IslandGlide, LayoutKey,
    LeftIsland, LeftTool, Modal, RightTool, Tab, TabAreas, TabDrop, TabItem, TabMenu, TreePanel,
};

/// Pending `ask_on_board` waiter owned by a chat session: `(question_id, board_id, session, tx, subs)`.
pub(in crate::workspace) type BoardAnswerWait = (
    String,
    String,
    WeakEntity<crate::agents::session::AgentSession>,
    futures::channel::oneshot::Sender<usize>,
    Vec<Subscription>,
);

/// Root view of the window: the tabs (one editor per document, terminal tabs moved from the panel)
/// and the active one among them, the search panels, the terminal panel, the overlay windows.
pub struct Workspace {
    pub(in crate::workspace) library: crate::workspace::library::LibraryView,
    pub(in crate::workspace) live_board: Option<super::live_board::LiveBoard>,
    pub(in crate::workspace) board_epoch: u64,
    pub(in crate::workspace) board_answers: HashMap<EntityId, BoardAnswerWait>,
    pub(in crate::workspace) board_pending_points: HashMap<(EntityId, String), String>,
    /// Project root: files (cmd-p) and text (cmd-shift-f) are searched within it.
    pub(in crate::workspace) root: Option<PathBuf>,
    pub(in crate::workspace) tabs: Vec<Tab>,
    /// The tab with the keyboard, or that had it last: the one in sight in the focused area.
    pub(in crate::workspace) active: usize,
    /// The areas the tabs stand in: what each shows and which has the keyboard.
    pub(in crate::workspace) areas: TabAreas,
    /// Focus handle of the empty window: without it, cmd-o, cmd-n, cmd-w, and cmd-q would not work.
    pub(in crate::workspace) focus_handle: FocusHandle,
    /// Unsaved documents are being reviewed: new close requests are ignored.
    pub(in crate::workspace) closing: bool,
    /// How many batches of files are still being read in the background.
    pub(in crate::workspace) loading: usize,
    /// Message in the empty window; when tabs are open, messages go to the editor's status bar.
    pub(in crate::workspace) notice: Option<SharedString>,
    /// A status bar message while a terminal tab is active; it goes away after a few seconds.
    pub(in crate::workspace) status_message: Option<SharedString>,
    pub(in crate::workspace) status_message_task: Option<Task<()>>,
    /// Where a tab, or a file of the tree, dragged over the areas would land: the strip shows a
    /// marker there, the content a highlight.
    pub(in crate::workspace) tab_drop: Option<TabDrop>,
    /// The window title and the "has unsaved changes" flag as last set.
    pub(in crate::workspace) title: String,
    pub(in crate::workspace) edited: bool,
    /// Overlay window above the tabs: command palette, file search.
    pub(in crate::workspace) modal: Option<Modal>,
    /// The overlay window that just closed, fading out without input (`crate::base::motion`).
    pub(in crate::workspace) leaving_modal: Option<crate::base::motion::Leaving<Modal>>,
    /// A plugin's form or text question over Settings (a sign-in from the plugin's page), the
    /// media viewer over a dialog (a plugin's profile gallery, FluxGram part 5): the one overlay
    /// window allowed above another, with a backdrop of its own; closing it gives what is under it
    /// the focus back.
    pub(in crate::workspace) over: Option<Modal>,
    /// [`Self::over`] that just closed, fading out.
    pub(in crate::workspace) leaving_over: Option<crate::base::motion::Leaving<Modal>>,
    /// Back / Forward along go-to-definition jumps, and the language server request in flight.
    pub(crate) navigation: crate::editor::navigation::NavState,
    /// The in-document find bar (between the tabs and the text).
    pub(in crate::workspace) find_bar: Entity<FindBar>,
    /// Project search panel (below the text).
    pub(in crate::workspace) project_search: Entity<ProjectSearch>,
    /// The file tree on the left; present only when there is a project root.
    pub(in crate::workspace) file_tree: Option<TreePanel>,
    /// What the left island shows — the tree, the commit window, the Claude console, a plugin's
    /// window — and what comes back when the one on top goes.
    pub(in crate::workspace) left: LeftIsland,
    /// The file last shown in the tree: the tree follows the active tab.
    pub(in crate::workspace) revealed: Option<PathBuf>,
    /// Git of the project: repositories, changes, the branch in the title bar; recreated with the
    /// root.
    pub(in crate::workspace) git: Entity<GitStore>,
    pub(in crate::workspace) _git_subscription: Subscription,
    /// The window the left island last showed: the title bar's button brings it back.
    pub(in crate::workspace) last_left: Option<LeftTool>,
    /// The tool strips: a button being dragged over them.
    pub(crate) strips: crate::frame::launchpad::Strips,
    /// The width shared by the tools in the left island.
    pub(in crate::workspace) left_width: ui::LeftIslandWidth,
    pub(in crate::workspace) left_resizing: bool,
    /// The commit window: in the left island instead of the tree (⌘0, ⌘K); made when first shown.
    pub(in crate::workspace) commit_panel: Option<CommitPanelHandle>,
    /// The plugin's window of the left island its plugin was last told is shown.
    pub(in crate::workspace) left_in_sight: Option<ToolKey>,
    /// Recent projects for the start screen, most recent first.
    pub(in crate::workspace) recent: Vec<PathBuf>,
    /// Language servers of the project; recreated with the root.
    pub(crate) lsp: Entity<LspStore>,
    /// Terminals: an island under the editor (⌥F12).
    pub(in crate::workspace) terminal_panel: Entity<TerminalPanel>,
    pub(in crate::workspace) terminal_open: bool,
    /// Running: the capsule, the panel under the editor, the marks in the code.
    pub(in crate::workspace) run: RunTool,
    /// Debugging: the breakpoints of the project.
    pub(in crate::workspace) debug: DebugTool,
    /// The tool windows of the island under the editor share its height.
    pub(in crate::workspace) bottom_height: ui::BottomIslandHeight,
    /// The Git window (⌘9): the log and histories; made when first shown, recreated with the git
    /// hub.
    pub(in crate::workspace) git_window: Option<GitWindowHandle>,
    pub(in crate::workspace) git_open: bool,
    /// The Problems panel (⌘6), over the Git window and the terminals: it keeps the project's
    /// problems whether it shows or not.
    pub(in crate::workspace) problems: Entity<ProblemsPanel>,
    pub(in crate::workspace) problems_open: bool,
    /// The notification center: the journal (the Notifications window) and the cards in the bottom
    /// right corner.
    pub(in crate::workspace) notification_center: Entity<NotificationCenter>,
    /// The island on the right: the tool window shown in it, if any.
    pub(in crate::workspace) right_tool: Option<RightTool>,
    /// The width of the island on the right, shared by its tool windows.
    pub(in crate::workspace) right_width: ui::RightIslandWidth,
    /// The islands of tool windows gliding open and closed (`crate::base::motion`).
    pub(in crate::workspace) left_glide: IslandGlide<LeftTool>,
    pub(in crate::workspace) bottom_glide: IslandGlide<BottomTool>,
    pub(in crate::workspace) right_glide: IslandGlide<RightTool>,
    /// The areas' strips (their scrolling and motion, `crate::base::tab_strip`) and the room the
    /// areas have.
    pub(in crate::workspace) tab_strip: AreaViews,
    /// The editor area fades in: the window took another project ("This Window"), or the first
    /// tab replaced the start screen. Since when.
    pub(in crate::workspace) fade_in: Option<Instant>,
    /// The bell's unread count as last drawn, and when it last grew (the badge bumps).
    pub(in crate::workspace) bell: std::cell::Cell<crate::base::badge::Bump>,
    /// The Notifications window (the journal of the notification center).
    pub(in crate::workspace) notifications_panel: Entity<NotificationsPanel>,
    /// The journal of notifications floats over the window ([`Self::open_journal`]).
    pub(in crate::workspace) journal_open: bool,
    /// The window's plugins: their commands, tool windows (in the island on the right), status
    /// bar items; they learn what happens in the window.
    pub(crate) plugins: Entity<PluginStore>,
    /// The start page over the whole window.
    pub(in crate::workspace) home: Home,
    /// Full-content Automations workspace mode (ADR-045 Part 2, ⇧⌘2); not persisted in project layout.
    pub(in crate::workspace) flows_open: bool,
    pub(in crate::workspace) flows_transition: Option<(Instant, f32)>,
    /// Per-window Automations UI observing global `FlowsModel` (created lazily on first open).
    pub(in crate::workspace) flows_view: Option<Entity<crate::flows::view::FlowsView>>,
    /// Claude Code: the window's sessions (stage 9).
    pub(crate) claude: Entity<AgentStore>,
    /// The Claude console: the sessions of the project, in the left island.
    pub(in crate::workspace) claude_console: Entity<AgentConsole>,
    /// The chat whose tab was last active: ⌘Esc from the console goes back to it.
    pub(in crate::workspace) claude_last_chat: Option<WeakEntity<AgentChat>>,
    /// The chats' events, by chat (a chat goes with its session).
    pub(in crate::workspace) claude_chat_subscriptions: Vec<(Entity<AgentChat>, Subscription)>,
    /// ⌥⌘K without a chat: the mention waits for the session being started.
    pub(in crate::workspace) claude_pending_mention: Option<String>,
    /// A session resumed by a click in the console: its tab shows, the keyboard stays in the
    /// console.
    pub(in crate::workspace) claude_keep_console_focus: bool,
    /// The tab that was active before ⌘Esc went to a chat tab: ⌘Esc there goes back to it.
    pub(in crate::workspace) claude_return: Option<TabItem>,
    /// The document last active in the editor: the chats mention its file and selection.
    pub(in crate::workspace) claude_last_editor: Option<WeakEntity<Editor>>,
    /// The cards that ask the user about a session's question, by session and the CLI's request:
    /// they expire once it is answered.
    pub(in crate::workspace) claude_attention:
        HashMap<(EntityId, String), crate::base::notification_center::NotificationId>,
    /// The context menu of an editor tab (the right button).
    pub(in crate::workspace) tab_menu: Option<TabMenu>,
    /// The window's frame as it last changed: saved with the project's state.
    pub(in crate::workspace) window_bounds: Option<WindowBounds>,
    /// What the project's state depends on besides the carets, as last drawn: when it changes, a
    /// save is scheduled.
    pub(in crate::workspace) layout: Option<LayoutKey>,
    /// The project's state as last saved (part 10.1): an unchanged one isn't written again.
    pub(in crate::workspace) saved_state: Option<ProjectState>,
    /// Saves the state a moment after the tabs or the layout changed.
    pub(in crate::workspace) state_save: Option<Task<()>>,
    /// The saved tabs are being read back: until they are in, nothing is saved (the half-restored
    /// window would be saved over the whole one).
    pub(in crate::workspace) restoring: bool,
    pub(in crate::workspace) _subscriptions: Vec<Subscription>,
}
