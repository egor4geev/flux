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
    /// A viewer over the whole window under the title bar, on a veil of its own: the picture popup
    /// (`image_popup`). It closes as a popup does, except that a click beside its picture is its
    /// own to handle; the title bar stays live, as under a dialog.
    Viewer,
}
