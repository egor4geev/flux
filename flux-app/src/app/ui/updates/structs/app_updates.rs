use flux_update::{Manifest, Version};
use gpui::Task;

use crate::app::model::updates::{Mode, Outcome, Phase, State};

/// The updates of the app.
pub struct Updates {
    pub(in crate::app::ui::updates) checking: bool,
    /// The most demanding check asked for while one runs.
    pub(in crate::app::ui::updates) mode: Mode,
    pub(in crate::app::ui::updates) outcome: Option<Outcome>,
    /// The newest version found that is newer than this one.
    pub(in crate::app::ui::updates) release: Option<Manifest>,
    pub(in crate::app::ui::updates) phase: Phase,
    /// Counts the downloads: the result of a cancelled one is dropped.
    pub(in crate::app::ui::updates) download: u64,
    pub(in crate::app::ui::updates) state: State,
    /// The version a card was shown for in this run: the daily check doesn't repeat it.
    pub(in crate::app::ui::updates) notified: Option<Version>,
    /// Flux is quitting to install the update.
    pub(in crate::app::ui::updates) restart_requested: bool,
    pub(in crate::app::ui::updates) _loop: Task<()>,
}
