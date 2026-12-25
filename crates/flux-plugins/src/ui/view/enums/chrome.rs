/// How a plugin's window is framed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chrome {
    /// The island on the right: the title and Hide in the header, the island's width.
    Island,
    /// A tab among the editor's tabs (API 0.3): the editor's width, the tab shows the title.
    Tab,
    /// The island on the left in place of the tree (API 0.5): the title and Hide in the header;
    /// the window gives it the left island's width.
    Left,
    /// A dialog in the middle of the window, over everything (API 0.5, `location = "dialog"`):
    /// the dialog's frame (`crate::dialog`) has the title and ×; the view is as tall as its
    /// content, scrolling when the frame stops growing. A tree in it is as tall as its rows.
    Dialog,
    /// A block of the plugin's Settings page (API 0.5, `location = "settings"`): no header (the
    /// page heads it with the title), the content's own height, no scrolling of its own — the
    /// page scrolls. A tree in it is as tall as its rows; two-line rows are cards with their
    /// buttons always shown (the accounts and their Sign Out).
    Settings,
    /// A large window over the app (API 0.12, `location = "window"`): the frame (`crate::dialog`)
    /// has the icon, the title, the view's first toolbar and ×; the view takes the height left.
    Window,
}
