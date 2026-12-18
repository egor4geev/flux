//! The application itself: its log and menu bar, updates over the air, feedback, the memory report, a second launch,
//! files the system asks Flux to open, keeping the computer awake, processes that outlive Flux, system shortcuts, and
//! the UI scenarios (the `scenario` feature).

pub(crate) mod log;
pub(crate) mod menu;

pub(crate) mod feedback;
pub(crate) mod leftovers;
pub(crate) mod memory_report;
pub(crate) mod memory_settings;
pub(crate) mod memory_status;
pub(crate) mod open_urls;
pub(crate) mod power;
#[cfg(feature = "scenario")]
pub(crate) mod scenario;
pub(crate) mod second_launch;
pub(crate) mod system_shortcuts;
pub(crate) mod update_notes;
pub(crate) mod update_settings;
pub(crate) mod updates;
