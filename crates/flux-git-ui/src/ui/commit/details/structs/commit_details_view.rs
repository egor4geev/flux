use std::collections::HashSet;
use std::time::Instant;

use gpui::{Entity, FocusHandle, ScrollHandle};

use crate::GitStore;
use crate::model::commit::details::{Loaded, Row};
use flux_base::motion::Disclosure;

pub struct CommitDetailsView {
    pub(in crate::ui::commit::details) git: Entity<GitStore>,
    pub(in crate::ui::commit::details) focus_handle: FocusHandle,
    pub(in crate::ui::commit::details) scroll: ScrollHandle,
    /// The repository, the commits shown (newest first) and, in a file's history, the file.
    pub(in crate::ui::commit::details) shown: Option<(usize, Vec<String>, Option<String>)>,
    /// The selection asked for last, as `shown`: until its details are read, the pane keeps
    /// showing the commits before it.
    pub(in crate::ui::commit::details) requested: Option<(usize, Vec<String>, Option<String>)>,
    /// `Reading` — nothing read to show yet.
    pub(in crate::ui::commit::details) loaded: Loaded,
    /// When what is shown came, and whether it fades in (`flux_base::motion`).
    pub(in crate::ui::commit::details) arrived: Option<(Instant, bool)>,
    /// The branches containing the (single) shown commit, once read.
    pub(in crate::ui::commit::details) branches: Option<Result<Vec<String>, String>>,
    /// Answers to an older selection are dropped.
    pub(in crate::ui::commit::details) generation: u64,
    pub(in crate::ui::commit::details) tree: bool,
    pub(in crate::ui::commit::details) collapsed: HashSet<String>,
    pub(in crate::ui::commit::details) rows: Vec<Row>,
    pub(in crate::ui::commit::details) selected: Option<usize>,
    /// The directories the user opens and closes: their chevrons turn, their rows unfold.
    pub(in crate::ui::commit::details) disclosure: Disclosure<String>,
}
