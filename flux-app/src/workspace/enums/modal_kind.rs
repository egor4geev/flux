/// The two kinds of overlay windows (wiki: "Design System", popups).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalKind {
    /// A light popup — a search list (palette, file search), a quick list or a menu (⌃V, branches,
    /// usages), an inline field (rename): a click outside closes it, and so does focus leaving it
    /// (for example, ⌘N opened a tab).
    Popup,
    /// A dialog with data entered or chosen (Push, New Branch, Settings): modal, as in JetBrains
    /// IDEs. The window behind it doesn't take clicks, a click outside doesn't close it, and
    /// shortcuts don't replace it with a popup; focus leaving it (a question on top of it) doesn't
    /// close it either.
    Dialog,
    /// A viewer (the picture popup, `image_popup`): a window in the middle on a dialog's backdrop
    /// that closes as a popup does — a click beside it, Esc — and opens over a dialog too.
    Viewer,
}
