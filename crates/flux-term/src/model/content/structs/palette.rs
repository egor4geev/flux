use crate::model::content::Rgb;

/// The colors cells are resolved with. The UI fills it from its theme; a program can override
/// single entries (OSC 4, 10, 11), and those overrides win.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// Default text color.
    pub foreground: Rgb,
    /// Default background: cells on it are reported without a background (the UI leaves them
    /// transparent); it is still used for inverse video and answered to programs that ask (OSC 11).
    pub background: Rgb,
    pub cursor: Rgb,
    /// Black, red, green, yellow, blue, magenta, cyan, white, then the same eight bright.
    pub ansi: [Rgb; 16],
}
