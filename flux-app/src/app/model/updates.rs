//! Update state, timing, the cards' words and dates and manual installation links.
/// The enums, one per file.
mod enums {
    pub(super) mod mode;
    pub(super) mod outcome;
    pub(super) mod phase;
    pub(super) mod status;
    pub(super) mod step;
}
/// The structs, one per file.
mod structs {
    pub(super) mod state;
}
/// The state file, release descriptions and preview data.
mod implementations {
    pub(super) mod release_words;
    #[cfg(any(feature = "scenario", test))]
    pub(super) mod scenario_phase;
    mod state;
    pub(super) mod state_file;
    mod status;
}

pub(in crate::app) use enums::mode::Mode;
pub use enums::outcome::Outcome;
pub use enums::phase::Phase;
pub use enums::status::Status;
pub(in crate::app) use enums::step::Step;
pub(in crate::app) use implementations::release_words::{describe, install_message};
pub use implementations::release_words::{release_date, release_page};
#[cfg(feature = "scenario")]
pub(in crate::app) use implementations::scenario_phase::preview_phase;
pub(in crate::app) use implementations::state_file::{due, now, state_path_for};
use implementations::state_file::{parse_state, state_json};
pub(in crate::app) use structs::state::State;
