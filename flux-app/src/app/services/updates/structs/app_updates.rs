use flux_update::{Manifest, Version};
use gpui::Task;

use crate::app::services::updates::{Mode, Outcome, Phase, State};

/// The updates of the app.
pub struct Updates {
    pub(in crate::app::services::updates) checking: bool,
    /// The most demanding check asked for while one runs.
    pub(in crate::app::services::updates) mode: Mode,
    pub(in crate::app::services::updates) outcome: Option<Outcome>,
    /// The newest version found that is newer than this one.
    pub(in crate::app::services::updates) release: Option<Manifest>,
    pub(in crate::app::services::updates) phase: Phase,
    /// Counts the downloads: the result of a cancelled one is dropped.
    pub(in crate::app::services::updates) download: u64,
    pub(in crate::app::services::updates) state: State,
    /// The version a card was shown for in this run: the daily check doesn't repeat it.
    pub(in crate::app::services::updates) notified: Option<Version>,
    /// Flux is quitting to install the update.
    pub(in crate::app::services::updates) restart_requested: bool,
    pub(in crate::app::services::updates) _loop: Task<()>,
}
