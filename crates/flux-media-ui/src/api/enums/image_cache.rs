//! The picture caches in the memory report.

/// A cache of decoded pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageCache {
    /// Plugins' pictures (`plugins::images`): FluxGram's avatars, photos, stickers' still
    /// pictures, link previews — within their budget.
    PluginPictures,
    /// FluxGram's media playing (`plugins::conversation::media`): the frames of videos, GIFs and
    /// round messages, the frames of animated stickers.
    PluginMedia,
    /// The picture viewer's tabs (`image_view`).
    ImageViewer,
    /// Videos open in tabs (`video_view`).
    VideoViewer,
    /// Pictures in agents' transcripts (`agents::transcript`): screenshots pasted into a message,
    /// pictures a tool read.
    Transcripts,
    /// gpui's own cache of pictures shown by path or bytes (`img`): the Markdown preview's
    /// pictures, logos, the message box's attachments — let go a while after no window draws
    /// them (`gpui::IMAGE_ASSET_IDLE`).
    Interface,
}
