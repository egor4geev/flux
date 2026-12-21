//! Flux's keys on each system (part 10.9). Flux grew up on macOS, and every binding is written
//! once, in macOS keys, by its module; [`bind_keys`] registers it as written on macOS and in
//! Windows keys elsewhere ([`windows_keys`]):
//!
//! - where the macOS key is the JetBrains macOS one for the action, the JetBrains Windows key for
//!   the same action (`WINDOWS_KEYS`: ⌘⌫ Delete Line → Ctrl+Y, ⌘, Settings → Ctrl+Alt+S, ⌘1 →
//!   Alt+1);
//! - text editing in the editor and the inputs by the system's conventions: Ctrl+←/→ by word,
//!   Home/End, Ctrl+Home/End, Ctrl+Backspace (the same table);
//! - no binding for what Windows has no place for (⌘H Hide) or keeps for itself (Alt+Tab,
//!   Ctrl+Esc);
//! - the rest by rule: ⌘ → Ctrl, ⌥ → Alt, ⌃ stays Ctrl, ⇧ stays Shift.
//!
//! The labels follow the same system: [`label`] turns a macOS label ("⇧⌘F", "⌘↵") into the
//! system's ("Ctrl+Shift+F", "Ctrl+Enter"). Linux will get its own keys; until then it gets the
//! Windows ones, as gpui's `secondary` is Ctrl there too.

/// The enums, one per file.
mod enums {
    pub(super) mod key_os;
}
/// The structs, one per file.
mod structs {
    pub(super) mod stroke;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod key_bindings;
    pub(super) mod key_labels;
    pub(super) mod key_os;
    pub(super) mod keystrokes;
    pub(super) mod stroke;
}

pub use enums::key_os::KeyOs;
pub use implementations::key_bindings::bind_keys;
pub use implementations::key_bindings::system_keys;
pub use implementations::key_bindings::windows_keys;
#[cfg(test)]
pub use implementations::key_labels::keys_label;
pub use implementations::key_labels::label;
pub use implementations::key_labels::secondary_alone;
pub use implementations::key_labels::shortcut;

use implementations::key_labels::parse;
use structs::stroke::Stroke;

pub use implementations::keystrokes::{keystroke_label, keystroke_label_for};
