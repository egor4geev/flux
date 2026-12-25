/// A slide of the tour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tour {
    /// Everything from the keyboard: ⌘P, ⇧⌘F, ⇧⌘P, ⌃`.
    Search,
    /// The code understood: ⌘B, ⌥F7, ⇧F6, ⌥↵.
    Code,
    /// Version control: ⌘K, ⇧⌘K, ⌘T, ⇧⌘B.
    Git,
    /// The agents beside the code: ⌘Esc, ⌥⌘K.
    Agents,
    /// The tool windows: ⌘1, ⌘0, ⌥F12, ⌘9.
    Windows,
}
