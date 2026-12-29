//! Progress strip view docked above the chat composer (part 2.1).

mod structs {
    pub(super) mod progress_bar_state;
}

mod implementations {
    pub(super) mod actions;
    pub(super) mod drawer;
    mod progress_bar_state;
    pub(super) mod rendering;
}

use implementations::actions::{
    click_step, dismiss_strip, ignores_activating_click, run_action, set_drawer_open,
    toggle_drawer, write_custom_reply,
};
use implementations::drawer::render_drawer;
pub use implementations::rendering::{question_fits, render};
pub use structs::progress_bar_state::{
    ActionCallback, AnswerCallback, BoardCallback, ProgressBarState, StepCallback,
};
