use std::collections::HashSet;

use flux_git::LineCounts;
use gpui::{Entity, FocusHandle, UniformListScrollHandle};

use crate::GitStore;
use crate::model::commit::details::Row;
use crate::ui::changed_files::{ListedFile, Menu};
use flux_base::motion::Disclosure;

pub(crate) struct ChangedFiles {
    /// The first of new files is chosen at once: the owner shows its diff beside the list.
    pub(in crate::ui::changed_files) picks_first: bool,
    pub(in crate::ui::changed_files) git: Entity<GitStore>,
    pub(in crate::ui::changed_files) repo: usize,
    pub(in crate::ui::changed_files) files: Vec<ListedFile>,
    /// Empty until they are read; a binary file isn't there.
    pub(in crate::ui::changed_files) counts: LineCounts,
    /// The rows are grouped by folder: the setting they were built with.
    pub(in crate::ui::changed_files) grouped: bool,
    pub(in crate::ui::changed_files) collapsed: HashSet<String>,
    pub(in crate::ui::changed_files) rows: Vec<Row>,
    pub(in crate::ui::changed_files) selected: Option<usize>,
    pub(in crate::ui::changed_files) scroll: UniformListScrollHandle,
    pub(in crate::ui::changed_files) focus_handle: FocusHandle,
    /// The folders the user opens and closes: their chevrons turn, their rows unfold.
    pub(in crate::ui::changed_files) disclosure: Disclosure<String>,
    pub(in crate::ui::changed_files) menu: Option<Menu>,
}
