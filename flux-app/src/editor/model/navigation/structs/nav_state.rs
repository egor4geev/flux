use gpui::Task;

use crate::editor::model::navigation::Place;

/// Places for Back and Forward, and the request in flight.
#[derive(Default)]
pub struct NavState {
    pub(in crate::editor::model::navigation) back: Vec<Place>,
    pub(in crate::editor::model::navigation) forward: Vec<Place>,
    /// The latest request: a new one replaces it, and the dropped task drops the server request
    /// (which cancels it on the server).
    pub(in crate::editor::model::navigation) pending: Option<Task<()>>,
}
