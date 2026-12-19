/// Where the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// An editor tab: the toolbar on top, the picture on the island.
    Tab,
    /// The picture popup (`image_popup`): bare over the window's veil — the popup draws the
    /// toolbar — rounded and lifted by a shadow; a press on the picture drags it, beside it closes
    /// the popup ([`ImageViewEvent::Dismiss`]). The focus stays with the popup.
    ///
    /// [`ImageViewEvent::Dismiss`]: crate::media::api::ImageViewEvent::Dismiss
    Popup,
}
