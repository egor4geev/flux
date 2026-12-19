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
    pub(super) mod decoded;
    pub(super) mod image_source;
    pub(super) mod load;
    pub(super) mod picture;
    pub(super) mod place;
    pub(super) mod zoom;
}
/// The structs, one per file.
mod structs {
    pub(super) mod hand_zoom;
    pub(super) mod loaded;
    pub(super) mod pan;
    pub(super) mod picture_view;
    pub(super) mod span;
    pub(super) mod zoom_glide;
}
/// Methods, trait implementations and picture loading, zoom and drawing.
mod implementations {
    pub(super) mod background;
    pub(super) mod bindings;
    pub(super) mod decoding;
    pub(super) mod file_types;
    mod image_source;
    pub(super) mod picture_view;
    pub(super) mod save_location;
    mod span;
    pub(super) mod toolbar;
    mod zoom_glide;
    pub(super) mod zoom_steps;
}

pub(crate) use crate::media::api::ImageViewEvent;
use enums::decoded::Decoded;
pub(crate) use enums::image_source::ImageSource;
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
use implementations::decoding::{MAX_RASTER, draw_svg, read};
pub(crate) use implementations::file_types::{is_image, is_svg};
#[cfg(test)]
use implementations::picture_view::PADDING;
pub(crate) use implementations::save_location::default_save_directory;
use implementations::toolbar::format_size;
pub(crate) use implementations::toolbar::svg_switch;
use implementations::zoom_steps::{MAX_ZOOM, MIN_ZOOM, pinch_zoom, wheel_zoom, zoom_step};
use structs::hand_zoom::HandZoom;
use structs::loaded::Loaded;
use structs::pan::Pan;
pub(crate) use structs::picture_view::ImageView;
use structs::span::Span;
use structs::zoom_glide::ZoomGlide;
