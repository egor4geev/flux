use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use flux_git::{BlameCommit, Repo};
use gpui::{SharedString, Task};

use crate::editor::git_gutter::PopupMotion;
use crate::editor::ui::blame::CommitPopup;

pub(in crate::editor::ui::blame) struct Annotations {
    pub(in crate::editor::ui::blame) repo_index: usize,
    pub(in crate::editor::ui::blame) repo: Repo,
    /// The file, relative to the working tree.
    pub(in crate::editor::ui::blame) relative: String,
    pub(in crate::editor::ui::blame) commits: Arc<Vec<BlameCommit>>,
    /// Per commit: its label (date, author) and its shade, 0 (the oldest) to 1 (the newest).
    pub(in crate::editor::ui::blame) labels: Vec<(SharedString, SharedString)>,
    pub(in crate::editor::ui::blame) shades: Vec<f32>,
    /// The commit of each line of the text; `None` — not committed yet.
    pub(in crate::editor::ui::blame) lines: Vec<Option<usize>>,
    /// The longest author label, in characters (the column's width).
    pub(in crate::editor::ui::blame) author_chars: usize,
    pub(in crate::editor::ui::blame) loaded: bool,
    /// When the first annotations came: their labels and shades fade in ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: crate::base::motion::FADE
    pub(in crate::editor::ui::blame) loaded_at: Option<Instant>,
    pub(in crate::editor::ui::blame) version: u64,
    pub(in crate::editor::ui::blame) task: Option<Task<()>>,
    /// The commit under the mouse (its lines are highlighted), and the popup.
    pub(in crate::editor::ui::blame) hovered: Option<usize>,
    pub(in crate::editor::ui::blame) popup: Option<CommitPopup>,
    /// The popup closing, and moving to another line.
    pub(in crate::editor::ui::blame) popup_motion: PopupMotion<CommitPopup>,
    pub(in crate::editor::ui::blame) popup_hovered: bool,
    pub(in crate::editor::ui::blame) popup_task: Option<Task<()>>,
    /// Whole messages read for the popup, by commit.
    pub(in crate::editor::ui::blame) messages: HashMap<usize, String>,
    /// The commit the gutter's menu was opened on.
    pub(in crate::editor::ui::blame) menu_commit: Option<usize>,
}
