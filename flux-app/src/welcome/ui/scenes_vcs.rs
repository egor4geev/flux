//! The tour's pictures of version control and of Claude Code ([`super::scenes`]): the commit window
//! with the changes and the log's graph; the chat beside the code with an edit and "Done".
//!
//! Both are pure functions of their show's `progress` (0 — before the task's keys, 1 — after), as
//! every picture of the tour. Their steps are cut with [`phase`] (eased) and [`linear`] (typing);
//! the islands slide open by their width, their contents keep their own width and are uncovered as
//! a drawer would be, so nothing reflows while a show runs.
//!
//! [`phase`]: crate::welcome::ui::scenes::phase

/// The enums, one per file.
mod enums {
    pub(super) mod log_message;
}
/// The structs, one per file.
mod structs {
    pub(super) mod change;
    pub(super) mod log_commit;
}
/// The code: the sample code before and after the edit, the pace of a show, the gaps of the
/// islands, the version control show — the commit window, the refs' labels, the log — the
/// editor, and the Claude Code show.
mod implementations {
    pub(super) mod claude_show;
    pub(super) mod commit_window;
    pub(super) mod editor;
    pub(super) mod island_gaps;
    pub(super) mod log;
    pub(super) mod ref_labels;
    pub(super) mod sample_code;
    pub(super) mod show_pace;
    pub(super) mod version_control_show;
}

use enums::log_message::LogMessage;
pub use implementations::claude_show::claude;
use implementations::commit_window::{COMMIT_WIDTH, commit_window};
use implementations::editor::{TABS_HEIGHT, editor_island};
use implementations::island_gaps::{flat, gap};
use implementations::log::log_island;
use implementations::ref_labels::{branch_label, tag_label};
use implementations::sample_code::{COLOR_RS, COLOR_RS_BEFORE};
use implementations::show_pace::linear;
pub use implementations::version_control_show::git;
use structs::change::Change;
use structs::log_commit::LogCommit;
