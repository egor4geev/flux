//! Keystrokes → the bytes a terminal program expects, by xterm conventions.
//!
//! Only keys that are not plain text are encoded here: Enter, Backspace, Tab, Escape, arrows,
//! Home/End, PageUp/PageDown, Insert/Delete, F-keys, control combinations, and the macOS
//! conveniences. Plain characters, including those typed with Option, arrive from the input method
//! as text and are written as UTF-8 by the UI.
//!
//! macOS conveniences on the shell's line (not on the alternate screen, where full-screen programs
//! get the real keys): ⌥←/⌥→ — a word back and forward (`ESC b`, `ESC f`), ⌘←/⌘→ — the start and the
//! end of the line (`^A`, `^E`), ⌥⌫ / ⌥⌦ — delete a word back / forward (`ESC DEL`, `ESC d`), ⌘⌫ /
//! ⌘⌦ — delete to the start / the end of the line (`^U`, `^K`), ⇧↵ — a new line without running the
//! command (`ESC CR`).
//!
//! The kitty keyboard protocol is off (alacritty's default): programs that ask for it get the
//! legacy encoding above.

/// The structs, one per file.
mod structs {
    pub(super) mod modifiers;
}
/// The code: the methods of the type above (named as its file) and the encoding of keys.
mod implementations {
    pub(super) mod key_encoding;
    mod modifiers;
}

pub use implementations::key_encoding::encode;
pub use structs::modifiers::Modifiers;
