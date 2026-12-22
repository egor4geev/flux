use gpui::Hsla;

/// Terminal colors: the defaults and the 16 ANSI colors programs pick from (`ls`, `git`, prompts).
/// The 256-color table and true colors are computed, not themed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalColors {
    pub foreground: Hsla,
    /// The background programs assume (inverse video, answers to color queries). The terminal
    /// itself is transparent: cells on the default background show the island.
    pub background: Hsla,
    pub cursor: Hsla,
    /// Black, red, green, yellow, blue, magenta, cyan, white, then the same eight bright.
    pub ansi: [Hsla; 16],
}
