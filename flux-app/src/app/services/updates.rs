//! Updates of Flux over the air (part 10.8), as in JetBrains IDEs: a few seconds after Flux starts
//! and then once a day (Settings → Updates: on or off, the channel) the newest release of the
//! channel is read from GitHub Releases ([`flux_update`]). A newer version is offered in a card —
//! What's New (its release notes, [`crate::app::update_notes`]), Update and Restart, Skip This Version.
//! Update and Restart downloads the archive in the background (its progress in the status bar, a
//! click there cancels it), checks it, and quits Flux the usual way — the questions about unsaved
//! documents and running commands included; once Flux has quit, a helper puts the new `Flux.app` in
//! place and starts it. Keeping Flux open in one of those questions keeps the update ready: a card
//! and the status bar offer Restart Now.
//!
//! Check for Updates… (the Flux menu, the command palette) asks at once and always answers: the
//! release notes of a new version, «Flux is up to date», or why the check failed. A version skipped
//! is offered again only by a check asked for.
//!
//! One [`Updates`] for the app, whatever the number of windows: the cards go to the active project
//! window. The version skipped and the time of the last check are kept in `updates.json` next to
//! `settings.json` (`FLUX_UPDATES_FILE` — another file; a scenario without it keeps nothing).
//! `FLUX_UPDATE_FEED` reads another `latest.json` ([`flux_update::check`]); in a scenario Flux
//! checks by itself only with it.

/// The enums, one per file.
mod enums {
    pub(super) mod mode;
    pub(super) mod outcome;
    pub(super) mod phase;
    pub(super) mod step;
}
/// The structs, one per file.
mod structs {
    pub(super) mod app_updates;
    pub(super) mod global_updates;
    pub(super) mod state;
}
/// The code: the updates' global and methods, the state file, checking, the cards' words and
/// dates, the actions, the cards, the status bar, a scenario's phase.
mod implementations {
    mod app_updates;
    pub(super) mod cards;
    pub(super) mod checking;
    mod global_updates;
    pub(super) mod release_words;
    #[cfg(feature = "scenario")]
    pub(super) mod scenario_phase;
    mod state;
    pub(super) mod state_file;
    pub(super) mod status_bar;
    pub(super) mod update_actions;
}

use enums::mode::Mode;
pub use enums::outcome::Outcome;
pub use enums::phase::Phase;
use enums::step::Step;
use implementations::cards::{
    active_workspace_window, automatic, dismiss_cards, in_active_workspace, offer,
};
pub use implementations::checking::CancelUpdate;
pub use implementations::checking::CheckForUpdates;
use implementations::checking::INTERVAL;
pub use implementations::checking::InstallUpdate;
use implementations::checking::LAUNCH_FLOOR;
pub use implementations::checking::OpenReleasePage;
pub use implementations::checking::RestartToUpdate;
use implementations::checking::STARTUP_DELAY;
pub use implementations::checking::ShowReleaseNotes;
pub use implementations::checking::SkipUpdate;
use implementations::checking::WAKE;
pub use implementations::checking::init;
pub use implementations::checking::updates;
use implementations::checking::with_updates;
pub(crate) use implementations::release_words::month_label;
pub use implementations::release_words::release_date;
use implementations::release_words::{available_card, describe};
#[cfg(feature = "scenario")]
use implementations::scenario_phase::scenario_phase;
use implementations::state_file::{
    due, now, parse_state, state_json, state_path_for, write_atomically,
};
pub use implementations::status_bar::status_item;
pub use implementations::update_actions::cancel_update;
pub use implementations::update_actions::install_update;
pub use implementations::update_actions::release_page;
pub use implementations::update_actions::restart_to_update;
use implementations::update_actions::show_release_notes;
pub use implementations::update_actions::skip_update;
use implementations::update_actions::{explain_cannot_install, install_on_quit};
use implementations::update_actions::{open_notes, open_release_page};
pub use structs::app_updates::Updates;
use structs::global_updates::GlobalUpdates;
use structs::state::State;
