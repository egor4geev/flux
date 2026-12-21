use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use gpui::{Entity, EntityId, FocusHandle, Subscription, Task, UniformListScrollHandle};

use crate::base::components as ui;
use crate::base::motion::Disclosure;
use crate::editor::Editor;
use crate::git::api::CommitAgentSource;
use crate::git::model::commit::panel::{ClaudeGroups, ClaudeList, Row, RowKey};
use crate::git::stash_panel::StashPanel;
use crate::git::ui::commit::panel::{CommitTab, Menu, TabPlaces};
use crate::git::{Change, GitStore};

pub struct CommitPanel {
    pub(in crate::git::ui::commit::panel) git: Entity<GitStore>,
    /// The tab shown: the commit or the stashes.
    pub(in crate::git::ui::commit::panel) tab: CommitTab,
    /// Where the tabs are, for the underline gliding between them.
    pub(in crate::git::ui::commit::panel) tab_places: Rc<TabPlaces>,
    /// When the tab was switched: its content fades in.
    pub(in crate::git::ui::commit::panel) tab_switched: Option<Instant>,
    pub(in crate::git::ui::commit::panel) stash: Entity<StashPanel>,
    pub(in crate::git::ui::commit::panel) message: Entity<Editor>,
    /// When a message was last put into the field (not typed): the text fades in.
    pub(in crate::git::ui::commit::panel) message_replaced: Option<Instant>,
    /// The message of a merge in progress (git's MERGE_MSG) put into an empty field: it goes away
    /// with the merge, unless it was edited.
    pub(in crate::git::ui::commit::panel) merge_message: Option<String>,
    pub(in crate::git::ui::commit::panel) amend: bool,
    /// The message Amend put into the field: turning Amend off takes it back, if it is unchanged.
    pub(in crate::git::ui::commit::panel) amend_message: Option<String>,
    /// The text of a plugin's commit message template (API 0.3) the field was offered last: it
    /// fills an empty field and goes away with its task while unedited, as a merge's message.
    pub(in crate::git::ui::commit::panel) template_offered: Option<String>,
    pub(in crate::git::ui::commit::panel) group_by_directory: bool,
    pub(in crate::git::ui::commit::panel) collapsed: HashSet<RowKey>,
    /// The nodes the user opens and closes: their chevrons turn, the rows they show unfold.
    pub(in crate::git::ui::commit::panel) disclosure: Disclosure<RowKey>,
    /// The changes and the visible rows, rebuilt when the git status or the view changes.
    pub(in crate::git::ui::commit::panel) changes: Vec<Change>,
    pub(in crate::git::ui::commit::panel) rows: Vec<Row>,
    /// Rows that arrived with a new status, and when they start to unfold: kept until they have.
    pub(in crate::git::ui::commit::panel) arrivals: HashMap<RowKey, Instant>,
    /// The rows were built from a status read whole: from now on, new rows arrive.
    pub(in crate::git::ui::commit::panel) rows_settled: bool,
    pub(in crate::git::ui::commit::panel) selected: Option<RowKey>,
    /// A commit is running: the buttons wait.
    pub(in crate::git::ui::commit::panel) committing: bool,
    /// The list of changes; the message field has its own.
    pub(in crate::git::ui::commit::panel) focus_handle: FocusHandle,
    pub(in crate::git::ui::commit::panel) scroll: UniformListScrollHandle,
    /// Shared with the project tree: the left island keeps its width whichever is shown.
    pub(in crate::git::ui::commit::panel) width: ui::LeftIslandWidth,
    pub(in crate::git::ui::commit::panel) resizing: bool,
    pub(in crate::git::ui::commit::panel) menu: Option<Menu>,
    /// Recent messages, for the history menu ([`UseMessage`] picks by index).
    ///
    /// [`UseMessage`]: crate::git::actions::UseMessage
    pub(in crate::git::ui::commit::panel) history: Vec<String>,
    /// Coding agents of the window: their sessions' changelists, the commit message they write.
    pub(in crate::git::ui::commit::panel) claude: Box<dyn CommitAgentSource>,
    pub(in crate::git::ui::commit::panel) claude_lists: Vec<ClaudeList>,
    /// A restored chat being read for its changed files ([`Self::read_unread_chats`]).
    pub(in crate::git::ui::commit::panel) chat_read: Option<Task<()>>,
    pub(in crate::git::ui::commit::panel) claude_groups: ClaudeGroups,
    /// Sessions without a process (resumed, stopped) whose files were checked against git once:
    /// those committed meanwhile left their changelist.
    pub(in crate::git::ui::commit::panel) claude_checked: HashSet<EntityId>,
    /// Claude writes the commit message.
    pub(in crate::git::ui::commit::panel) generating: Option<Task<()>>,
    /// When it started: Claude's mark pulses from then.
    pub(in crate::git::ui::commit::panel) generating_since: Option<Instant>,
    /// Kills its `claude -p`: a second click, or the country check blocking Claude.
    pub(in crate::git::ui::commit::panel) generating_stop: Option<Arc<AtomicBool>>,
    pub(in crate::git::ui::commit::panel) _subscriptions: Vec<Subscription>,
}
