//! The tour (five slides): a way of working in Flux, its keys, and a small window of Flux drawn in the
//! chosen theme ([`super::pictures`]). Each slide has a live task — "Try it: press ⌘P": the keys are
//! bound in the guide's own context to [`TryTask`], and pressing them marks the task done and shows in
//! the picture what Flux would do. They never leave the guide.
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
/// The code: the live tasks, their keys, the slides' words, the slide.
mod implementations {
    pub(super) mod slide;
    pub(super) mod slide_words;
    pub(super) mod task_keys;
    mod tasks;
}

pub use implementations::slide::render;
use implementations::slide_words::copy;
pub use implementations::task_keys::bind_keys;
use implementations::task_keys::task_action;
use structs::slide_copy::Copy;
pub use structs::tasks::Tasks;
