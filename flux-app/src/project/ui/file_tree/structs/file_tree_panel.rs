use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use flux_fs::Watcher;
use flux_fs::tree::{FileTree, Row};
use gpui::{ClipboardItem, Entity, FocusHandle, Subscription, Task, UniformListScrollHandle};

use crate::base::components as ui;
use crate::base::motion;
use crate::project::model::file_tree::Clipboard;
use crate::project::ui::file_tree::{Edit, Glow, Menu, Reflow};

/// File tree panel: one per window; it lives as long as the window keeps the same project root.
pub struct FileTreePanel {
    pub(in crate::project::ui::file_tree) root: PathBuf,
    pub(in crate::project::ui::file_tree) tree: FileTree,
    /// Visible rows, rebuilt on every tree change.
    pub(in crate::project::ui::file_tree) rows: Vec<Row>,
    /// The selected row, tracked by path, so it survives directory re-reads.
    pub(in crate::project::ui::file_tree) selected: Option<PathBuf>,
    /// Select this path as soon as the directories leading to it have been read (reveal, new file).
    pub(in crate::project::ui::file_tree) reveal_target: Option<PathBuf>,
    pub(in crate::project::ui::file_tree) focus_handle: FocusHandle,
    pub(in crate::project::ui::file_tree) scroll: UniformListScrollHandle,
    /// Shared with the commit window, which takes the tree's place in the left island.
    pub(in crate::project::ui::file_tree) width: ui::LeftIslandWidth,
    /// Reads in flight: the number of the latest request per directory.
    pub(in crate::project::ui::file_tree) reads: HashMap<PathBuf, u64>,
    pub(in crate::project::ui::file_tree) next_read: u64,
    pub(in crate::project::ui::file_tree) edit: Option<Edit>,
    pub(in crate::project::ui::file_tree) clipboard: Option<Clipboard>,
    /// The system clipboard's files that were cut and have been pasted (or the tree's cut undone
    /// with Esc): they have left where it says they are, so ⌘V doesn't paste them again.
    pub(in crate::project::ui::file_tree) spent_cut: Option<ClipboardItem>,
    pub(in crate::project::ui::file_tree) menu: Option<Menu>,
    /// Where the dragged row would be dropped: the directory under the cursor.
    pub(in crate::project::ui::file_tree) drop_target: Option<PathBuf>,
    /// The drop target before this one, and when it changed: the highlight crossfades.
    pub(in crate::project::ui::file_tree) drop_fade: Option<(Option<PathBuf>, Instant)>,
    /// Directories the user opened and closed: chevrons turn, the rows shown unfold.
    pub(in crate::project::ui::file_tree) disclosure: motion::Disclosure<PathBuf>,
    /// The row that has just arrived.
    pub(in crate::project::ui::file_tree) glow: Option<Glow>,
    /// A redraw on the 30 fps grid is asked for: the glow fades on it.
    pub(in crate::project::ui::file_tree) glow_tick: bool,
    /// How tall a row is (`ui::metrics`), as last drawn.
    pub(in crate::project::ui::file_tree) row_height: f32,
    /// Rows gliding to their new places.
    pub(in crate::project::ui::file_tree) reflow: Reflow,
    /// The panel's own renames and moves (`from`, `to`) since the rows were last built: those rows
    /// glide to their new places.
    pub(in crate::project::ui::file_tree) renamed: Vec<(PathBuf, PathBuf)>,
    /// A reveal is opening the directories leading to its file: the rows simply change.
    pub(in crate::project::ui::file_tree) revealing: bool,
    /// The width is being dragged: the handle stays highlighted while the drag lasts.
    pub(in crate::project::ui::file_tree) resizing: bool,
    pub(in crate::project::ui::file_tree) _watcher: Option<Watcher>,
    pub(in crate::project::ui::file_tree) _watch_task: Task<()>,
    /// Git of the project: names are colored by their change (set by the workspace).
    pub(in crate::project::ui::file_tree) git: Option<Entity<crate::git::GitStore>>,
    pub(in crate::project::ui::file_tree) _git_subscription: Option<Subscription>,
    /// The window's plugins: the context menu shows their items (part 8.2).
    pub(in crate::project::ui::file_tree) plugins: Option<Entity<crate::plugins::PluginStore>>,
}
