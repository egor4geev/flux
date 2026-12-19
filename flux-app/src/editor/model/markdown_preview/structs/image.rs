use crate::editor::model::markdown_preview::Dimension;

/// A picture: `![alt](src)`, `<img src alt width>`, maybe inside a link.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub src: String,
    pub alt: String,
    /// The `width` attribute: pixels or a share of the column.
    pub width: Option<Dimension>,
    /// The `height` attribute, in pixels.
    pub height: Option<f32>,
    /// Where a click on the picture goes (`[![alt](src)](link)`, `<a href><img></a>`).
    pub link: Option<String>,
    /// The picture's own size in pixels, once read from its file.
    pub size: Option<(f32, f32)>,
}
