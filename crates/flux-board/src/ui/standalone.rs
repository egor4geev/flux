//! Full-screen standalone board view without chat (3.3): top bar, neighbor navigation,
//! explicit data refresh confirmation, lazy snapshot stage, and host page bounds reporting.

mod enums {
    pub(super) mod standalone_bar_mode;
}
mod structs {
    pub(super) mod standalone_board;
}
mod implementations {
    pub(super) mod bar;
    pub(super) mod keys;
    pub(super) mod stage;
    pub(super) mod standalone_board;
}

pub use implementations::keys::{
    Back, FirstBoard, LastBoard, MenuConfirm, MenuDown, MenuUp, NextBoard, PrevBoard,
    RequestRefresh, ToggleBar, init,
};
pub use structs::standalone_board::StandaloneBoard;
