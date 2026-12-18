//! Links in terminal output: URLs and file locations — `src/main.rs:12:5` (rustc, go, gcc, grep -n,
//! rg --vimgrep), `src/app.ts(12,5)` (tsc), `File "app.py", line 3` (Python), `at f (/abs/x.js:10:5)`
//! (node), `/abs/path`, `~/path`, `./a`, `README.md`. OSC 8 hyperlinks set by the program are links
//! too ([`crate::Terminal::link_at`]).
//!
//! Detection is textual and generous: a word with a slash, an extension, or a line number is a
//! candidate, and [`resolve`] keeps only what exists on disk. Plain words are not candidates.
//!
//! [`resolve`]: crate::paths::resolve

/// The enums, one per file.
mod enums {
    pub(super) mod link_target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod line_cell;
    pub(super) mod link;
}
/// The code: the methods of the types above (named as their files) and the detection of links.
mod implementations {
    mod line_cell;
    pub(super) mod link_detection;
}

pub use enums::link_target::LinkTarget;
pub use implementations::link_detection::find_at;
pub(crate) use implementations::link_detection::in_grid;
use structs::line_cell::LineCell;
pub use structs::link::Link;
