//! The application itself: its log and menu bar, updates over the air, feedback, the memory report, a second launch,
//! files the system asks Flux to open, keeping the computer awake, processes that outlive Flux, system shortcuts, and
//! the UI scenarios (the `scenario` feature).
//!
//! By layers: the menu bar and the application's actions (`actions`), decisions without a window (`model`), the
//! settings pages and the release notes (`ui`), and the log, updates, power, processes and the scenarios
//! (`services`).

/// The menu bar, the application's actions and their key bindings.
pub(crate) mod actions;
/// Decisions without a window: the checks of Diagnostics, the feedback report, the system shortcuts, update state and
/// dates.
mod model {
    pub(crate) mod diagnostics;
    pub(crate) mod feedback;
    pub(crate) mod system_shortcuts;
    pub(crate) mod updates;
}
/// Views: the memory and updates settings pages, the release notes, update cards and progress.
mod ui {
    pub(crate) mod memory_settings;
    pub(crate) mod update_notes;
    pub(crate) mod update_settings;
    pub(crate) mod updates;
}
/// The system around Flux: the log, updates, its picture in the Dock, the memory report, power, processes, a second
/// launch, the scenarios.
mod services {
    #[cfg(target_os = "macos")]
    pub(crate) mod appkit;
    #[cfg(target_os = "macos")]
    pub(crate) mod dock_icon;
    pub(crate) mod leftovers;
    pub(crate) mod log;
    pub(crate) mod memory_report;
    pub(crate) mod memory_status;
    pub(crate) mod open_urls;
    pub(crate) mod power;
    #[cfg(feature = "scenario")]
    pub(crate) mod scenario;
    pub(crate) mod second_launch;
    pub(crate) mod updates;
}

pub(crate) use actions as menu;
pub(crate) use model::{diagnostics, feedback, system_shortcuts};
#[cfg(target_os = "macos")]
pub(crate) use services::appkit;
#[cfg(feature = "scenario")]
pub(crate) use services::scenario;
#[cfg(windows)]
pub(crate) use services::second_launch;
pub(crate) use services::{leftovers, log, memory_report, memory_status, open_urls, power};
pub(crate) use ui::{memory_settings, update_notes, update_settings};

/// Updates over the air, their presentation and commands.
pub(crate) mod updates {
    pub(crate) use super::model::updates::{Outcome, Phase, Status, release_date, release_page};
    pub(crate) use super::ui::updates::{
        CheckForUpdates, Updates, cancel_update, init, install_update, restart_to_update,
        skip_update, status_item, updates,
    };
}
