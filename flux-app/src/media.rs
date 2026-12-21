//! Pictures and video: the picture tab, the media viewer popup, video and sound playback, and the count of the decoded
//! pictures Flux holds.

/// Cache counts, viewer items and events shared with the rest of the window.
pub(crate) mod api;
/// The decoded pictures held by each cache, picture data, details and zoom geometry.
mod model {
    pub(crate) mod image_memory;
    pub(crate) mod image_view;
}
/// The picture tab, media popup, video player and playback controls.
mod ui {
    pub(crate) mod image_popup;
    pub(crate) mod image_view;
    pub(crate) mod now_playing;
    pub(crate) mod video_view;
}

/// Picture files, background decoding, decoded cache and SVG drawing.
mod services {
    pub(crate) mod image_view;
    pub(crate) mod pictures;
}

pub(crate) use model::image_memory;
pub(crate) use services::pictures;
pub(crate) use ui::{image_popup, now_playing, video_view};

/// The picture tab and the view shared with the popup.
pub(crate) mod image_view {
    pub(crate) use super::api::ImageViewEvent;
    pub(crate) use super::model::image_view::{ImageSource, is_image, is_svg};
    pub(crate) use super::services::image_view::default_save_directory;
    #[cfg(doc)]
    pub(crate) use super::ui::image_view::Place;
    #[cfg(feature = "scenario")]
    pub(crate) use super::ui::image_view::scenario;
    pub(crate) use super::ui::image_view::{
        ActualSize, FitToWindow, ImageView, ShowPreview, ZoomIn, ZoomOut, init, svg_switch,
    };
}
