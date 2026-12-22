use crate::app::services::memory_report::report::{Owner, TreeFacts, WindowFacts};
use crate::media::image_memory::ImageCacheFacts;

/// What the app knows about itself: read on the UI thread, cheap.
#[derive(Debug, Clone, Default)]
pub struct AppFacts {
    pub windows: Vec<WindowFacts>,
    /// The screens' sizes in points.
    pub screens: Vec<(f32, f32)>,
    pub owners: Vec<Owner>,
    pub trees: Vec<TreeFacts>,
    /// The caches of decoded pictures that hold one.
    pub images: Vec<ImageCacheFacts>,
}
