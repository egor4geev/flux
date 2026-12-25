use crate::search::model::project_search::PreviewPlace;

/// The place of the project search window in the window of Flux.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::search) struct SearchFrame {
    /// From the title bar.
    pub(in crate::search) top: f32,
    pub(in crate::search) width: f32,
    pub(in crate::search) height: f32,
    pub(in crate::search) preview: PreviewPlace,
}
