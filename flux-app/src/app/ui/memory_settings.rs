//! Settings → Memory (release 0.9.0): the memory report on a page — how much memory Flux takes
//! now and at its peak, with the programs it started; what its memory is made of; those programs
//! by who started them; the plugins; the grammars; the windows and screens. Copy and Save to File…
//! give the report as text ([`MemoryReport::to_text`]) for a bug report, and a switch shows Flux's
//! memory in the status bar ([`crate::app::memory_status`]). Help → Memory Report ([`ShowMemoryReport`])
//! opens Settings here.
//!
//! The page refreshes every [`REFRESH`] while it shows; nothing runs while it doesn't (the task
//! lives with [`MemorySettingsPage::set_shown`]). The report is asked from a task, not from a
//! render or a listener: it reads every window, and the window being updated can't be read.

/// The enums, one per file.
mod enums {
    pub(super) mod part;
}
/// The structs, one per file.
mod structs {
    pub(super) mod folded;
    pub(super) mod memory_settings_page;
}
/// The code: the page and its view, its parameter, the Help menu's action, the parts of the report, their rows and
/// columns, sizes and the file's name.
mod implementations {
    pub(super) mod memory_report_action;
    pub(super) mod memory_settings_page;
    pub(super) mod params;
    pub(super) mod parts;
    pub(super) mod size_and_file_labels;
    pub(super) mod table_parts;
}

use enums::part::Part;
pub use implementations::memory_report_action::ShowMemoryReport;
#[cfg(doc)]
use implementations::memory_settings_page::REFRESH;
pub(crate) use implementations::params::params;
use implementations::parts::folded;
use implementations::size_and_file_labels::file_name;
pub use implementations::size_and_file_labels::size_label;
use implementations::size_and_file_labels::today;
use implementations::table_parts::{
    COUNT_WIDTH, VALUE_WIDTH, columns, empty, measured, remark, row, rows, tile, value,
};
use structs::folded::Folded;
pub use structs::memory_settings_page::MemorySettingsPage;

#[cfg(doc)]
use crate::app::memory_report::MemoryReport;
