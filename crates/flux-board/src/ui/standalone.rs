//! Full-screen standalone board view without chat (3.3): top bar, neighbor navigation,
//! explicit data refresh confirmation, lazy snapshot stage, and host page bounds reporting.

mod enums {
    pub(super) mod standalone_bar_mode;
    pub(super) mod standalone_motion_phase;
}
mod structs {
    pub(super) mod standalone_board;
    pub(super) mod standalone_handoff;
    pub(super) mod standalone_motion;
}
mod implementations {
    pub(super) mod bar;
    pub(super) mod keys;
    pub(super) mod stage;
    pub(super) mod standalone_board;
    pub(super) mod standalone_motion;
    pub(super) mod transition_paint;
}

pub use enums::standalone_motion_phase::TargetRectLookup;
pub use implementations::keys::{
    Back, FirstBoard, LastBoard, MenuConfirm, MenuDown, MenuUp, NextBoard, PrevBoard,
    RequestRefresh, ToggleBar, init,
};
pub use structs::standalone_board::StandaloneBoard;
pub use structs::standalone_handoff::StandaloneHandoff;
