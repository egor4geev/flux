//! Pictures in an editor tab (part 10.2): image files — PNG, JPEG, GIF, WebP, BMP, ICO, TIFF, SVG —
//! and Claude's pictures from the chat (a thumbnail clicked). The picture fits the tab at first (a
//! small one keeps its size), ⌘= / ⌘− zoom, ⌘ with the wheel and a pinch on the trackpad zoom
//! around the pointer, 1:1 shows it pixel for point, a checkerboard shows through transparency,
//! and a large one is looked around by scrolling or dragging. Raster pictures are decoded once in
//! the background; an SVG is drawn by resvg at the size it is shown, so it stays sharp at any zoom.
//! An SVG file is text as well: Text / Preview in the toolbar switch between this tab and the
//! file's editor tab (JetBrains IDEs have the pair).
//!
//! The picture popup (`image_popup`) shows Claude's pictures with the same view, bare
//! ([`Place::Popup`]): no toolbar of its own, a wider margin, the picture rounded and lifted by a
//! shadow, and a click beside it closes the popup.

/// The enums, one per file.
mod enums {
    pub(super) mod load;
    pub(super) mod picture;
    pub(super) mod place;
    pub(super) mod zoom;
}
/// The structs, one per file.
mod structs {
    pub(super) mod picture_view;
    pub(super) mod zoom_glide;
}
/// Methods, trait implementations and picture loading, zoom and drawing.
mod implementations {
    pub(super) mod background;
    pub(super) mod bindings;
    mod image_source;
    mod picture_view;
    pub(super) mod toolbar;
    mod zoom_glide;
}

use enums::load::Load;
use enums::picture::Picture;
pub(crate) use enums::place::Place;
use enums::zoom::Zoom;
use implementations::background::{checkerboard, message};
#[cfg(feature = "scenario")]
pub(crate) use implementations::bindings::scenario;
pub(crate) use implementations::bindings::{
    ActualSize, CONTEXT, FitToWindow, ShowPreview, ShowText, ZoomIn, ZoomOut, init,
};
pub(crate) use implementations::toolbar::svg_switch;
pub(crate) use structs::picture_view::ImageView;
use structs::zoom_glide::ZoomGlide;
