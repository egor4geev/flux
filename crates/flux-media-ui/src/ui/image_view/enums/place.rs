/// Where the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// An editor tab: the toolbar on top, the picture on the island.
    Tab,
    /// The picture popup (`image_popup`): bare, up to the edges — the popup's own window has the
    /// buttons. The focus stays with the popup.
    Popup,
    /// One of two versions in the diff viewer: as a tab, without the buttons for the file.
    Side,
}
