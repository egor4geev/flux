use gpui::AnyElement;

/// What the panel draws under its header.
pub(in crate::ui::problems) struct ListView {
    /// The servers that don't check the code.
    pub(in crate::ui::problems) cards: Vec<AnyElement>,
    /// The list, or what is there instead of it.
    pub(in crate::ui::problems) body: AnyElement,
    /// The numbers of the scopes mean something: the servers have spoken.
    pub(in crate::ui::problems) counted: bool,
}
