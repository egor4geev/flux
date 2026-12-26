//! Pure state and derivation for the progress strip docked above the chat composer (part 2.1).

mod enums {
    pub(super) mod progress_action_kind;
    pub(super) mod step_state;
    pub(super) mod strip_kind;
    pub(super) mod strip_layout;
}

mod structs {
    pub(super) mod board_hint;
    pub(super) mod progress_action;
    pub(super) mod progress_option;
    pub(super) mod progress_override;
    pub(super) mod progress_question;
    pub(super) mod progress_snapshot;
    pub(super) mod progress_state;
    pub(super) mod progress_step;
}

mod implementations {
    mod board_hint;
    pub(super) mod derive;
    mod progress_state;
    mod step_state;
    mod strip_layout;
}

pub use enums::progress_action_kind::ProgressActionKind;
pub use enums::step_state::StepState;
pub use enums::strip_kind::StripKind;
pub use enums::strip_layout::StripLayout;
pub use implementations::derive::{count_turns, derive_snapshot};
pub use structs::board_hint::BoardHint;
pub use structs::progress_action::ProgressAction;
pub use structs::progress_option::ProgressOption;
pub use structs::progress_override::ProgressOverride;
pub use structs::progress_question::ProgressQuestion;
pub use structs::progress_snapshot::ProgressSnapshot;
pub use structs::progress_state::ProgressState;
pub use structs::progress_step::ProgressStep;
