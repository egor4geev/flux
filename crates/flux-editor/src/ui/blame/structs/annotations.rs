use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use flux_git::{BlameCommit, Repo};
use gpui::{SharedString, Task};

use crate::git_gutter::PopupMotion;
use crate::ui::blame::CommitPopup;

pub(in crate::ui::blame) struct Annotations {
    pub(in crate::ui::blame) repo_index: usize,
    pub(in crate::ui::blame) repo: Repo,
    /// The file, relative to the working tree.
    pub(in crate::ui::blame) relative: String,
    pub(in crate::ui::blame) commits: Arc<Vec<BlameCommit>>,
    /// Per commit: its label (date, author) and its shade, 0 (the oldest) to 1 (the newest).
    pub(in crate::ui::blame) labels: Vec<(SharedString, SharedString)>,
    pub(in crate::ui::blame) shades: Vec<f32>,
    /// The commit of each line of the text; `None` — not committed yet.
    pub(in crate::ui::blame) lines: Vec<Option<usize>>,
    /// The longest author label, in characters (the column's width).
    pub(in crate::ui::blame) author_chars: usize,
    pub(in crate::ui::blame) loaded: bool,
    /// When the first annotations came: their labels and shades fade in ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(in crate::ui::blame) loaded_at: Option<Instant>,
    pub(in crate::ui::blame) version: u64,
    pub(in crate::ui::blame) task: Option<Task<()>>,
    /// The commit under the mouse (its lines are highlighted), and the popup.
    pub(in crate::ui::blame) hovered: Option<usize>,
    pub(in crate::ui::blame) popup: Option<CommitPopup>,
    /// The popup closing, and moving to another line.
    pub(in crate::ui::blame) popup_motion: PopupMotion<CommitPopup>,
    pub(in crate::ui::blame) popup_hovered: bool,
    pub(in crate::ui::blame) popup_task: Option<Task<()>>,
    /// Whole messages read for the popup, by commit.
    pub(in crate::ui::blame) messages: HashMap<usize, String>,
    /// The commit the gutter's menu was opened on.
    pub(in crate::ui::blame) menu_commit: Option<usize>,
}
