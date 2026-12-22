use crate::model::content::MouseMode;

/// Terminal modes that change how keys, the mouse, paste, and focus are encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TermMode {
    /// Cursor keys send SS3 sequences (DECCKM): `ESC O A` instead of `ESC [ A`.
    pub app_cursor: bool,
    /// Keypad application mode (DECKPAM).
    pub app_keypad: bool,
    /// A full-screen program (vim, less, htop) is on the alternate screen.
    pub alt_screen: bool,
    pub bracketed_paste: bool,
    /// The program wants `ESC [ I` / `ESC [ O` on focus changes.
    pub focus_reporting: bool,
    pub mouse: MouseMode,
    /// SGR mouse encoding (1006).
    pub mouse_sgr: bool,
    /// UTF-8 mouse encoding (1005).
    pub mouse_utf8: bool,
    /// On the alternate screen, the wheel sends arrow keys (1007).
    pub alternate_scroll: bool,
    /// Enter sends CR LF (LNM).
    pub line_feed_new_line: bool,
}
