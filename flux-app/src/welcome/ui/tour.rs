//! The tour (five slides): a way of working in Flux, its keys, and a picture Flux draws in the
//! chosen theme ([`super::scenes`]). Each slide has a live task — "Try it: press ⌘P": the keys are
//! bound in the guide's own context to [`TryTask`], and pressing them plays the picture's
//! little show (the search opens in it) and marks the task done. The picture also plays once by
//! itself a moment after the slide shows.
//!
//! The keys a slide lists and the keys of its task are read from the keymap — the bindings of the
//! actions themselves — so the tour teaches the keys Flux answers to.
//!
//! [`TryTask`]: crate::welcome::actions::TryTask

/// The structs, one per file.
mod structs {
    pub(super) mod slide_copy;
    pub(super) mod tasks;
}
/// The code: the timing of a show, the live tasks, their keys, the slides' words, the slide.
mod implementations {
    pub(super) mod show_timing;
    pub(super) mod slide;
    pub(super) mod slide_words;
    pub(super) mod task_keys;
    mod tasks;
}

pub use implementations::show_timing::show_duration;
use implementations::show_timing::{AUTOPLAY_DELAY, progress_at};
pub use implementations::slide::render;
use implementations::slide_words::copy;
pub use implementations::task_keys::bind_keys;
use implementations::task_keys::task_action;
use structs::slide_copy::Copy;
pub use structs::tasks::Tasks;
