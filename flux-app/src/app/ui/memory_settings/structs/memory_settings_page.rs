use std::collections::HashSet;
use std::path::PathBuf;

use gpui::Task;

use crate::app::memory_report::MemoryReport;
use crate::app::ui::memory_settings::Part;
#[cfg(doc)]
use crate::app::ui::memory_settings::REFRESH;
use crate::base::components as ui;

/// The page, made when Settings first show it.
pub struct MemorySettingsPage {
    /// The last report; `None` until the first one comes.
    pub(in crate::app::ui::memory_settings) report: Option<MemoryReport>,
    /// Asks for a report every [`REFRESH`] while the page shows.
    pub(in crate::app::ui::memory_settings) refresh: Option<Task<()>>,
    /// The parts that are unfolded, as long as Settings are open.
    pub(in crate::app::ui::memory_settings) open: HashSet<Part>,
    pub(in crate::app::ui::memory_settings) copied: ui::Copied,
    /// What Save to File… did last: where the report went, or why it couldn't.
    pub(in crate::app::ui::memory_settings) saved: Option<Result<PathBuf, String>>,
}
