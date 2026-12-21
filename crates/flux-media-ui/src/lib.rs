//! Pictures and video: the picture tab, the media viewer popup, video and sound playback, and the count of the decoded
//! pictures Flux holds.

/// Cache counts, viewer items and events shared with the rest of the window.
pub mod api;
/// The decoded pictures held by each cache, picture data, details and zoom geometry.
mod model {
    pub mod image_memory;
    pub mod image_view;
}
/// The picture tab, media popup, video player and playback controls.
mod ui {
    pub mod image_popup;
    pub mod image_view;
    pub mod now_playing;
    pub mod video_view;
}

/// Picture files, background decoding, decoded cache and SVG drawing.
mod services {
    pub mod image_view;
    pub mod pictures;
}

pub use model::image_memory;
pub use services::pictures;
pub use ui::{image_popup, now_playing, video_view};

/// The picture tab and the view shared with the popup.
pub mod image_view {
    pub use super::api::ImageViewEvent;
    pub use super::model::image_view::{ImageSource, is_image, is_svg};
    pub use super::services::image_view::default_save_directory;
    #[cfg(doc)]
    pub use super::ui::image_view::Place;
    #[cfg(feature = "scenario")]
    pub use super::ui::image_view::scenario;
    pub use super::ui::image_view::{
        ActualSize, FitToWindow, ImageView, ShowPreview, ZoomIn, ZoomOut, init, svg_switch,
    };
}
