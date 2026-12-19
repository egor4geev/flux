//! `settings.json` as a file (part 10.5). Flux reads it again whenever it changes on disk — saved in
//! a tab of Flux, edited by another program, written by Flux itself — and puts what changed in
//! use: the language servers follow by themselves (they observe the settings), the theme, the
//! icons, the look and the scale of the windows and the interface language are applied here; the
//! rest is read where it is used. A file that isn't valid JSON is left as it is: a notification
//! says where it broke, Flux keeps the settings it has and doesn't write the file until it is
//! fixed. "Open Settings File" (the command palette, Settings → Language Servers, the
//! notification) opens it in a tab of the window; an open tab follows the file like any other.

/// The structs, one per file.
mod structs {
    pub(super) mod watching;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod file_watching;
    pub(super) mod settings_window;
    pub(super) mod watching;
}

pub use implementations::file_watching::init;
pub use implementations::settings_window::open;
pub(crate) use implementations::settings_window::workspace_window;

use implementations::settings_window::workspace_windows;
use structs::watching::Watching;
