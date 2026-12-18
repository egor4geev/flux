/// A slide of the tour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tour {
    /// Everything from the keyboard: ⌘P, ⇧⌘F, ⇧⌘P, ⌃`.
    Search,
    /// The code understood: ⌘B, ⌥F7, ⇧F6, ⌥↵.
    Code,
    /// Version control: ⌘K, ⇧⌘K, ⌘T, ⇧⌘B.
    Git,
    /// Claude Code beside the code: ⌘Esc, ⌥⌘K.
    Claude,
    /// The tool windows: ⌘1, ⌘0, ⌥F12, ⌘9.
    Windows,
}
