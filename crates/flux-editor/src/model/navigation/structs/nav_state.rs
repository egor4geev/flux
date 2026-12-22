use gpui::Task;

use crate::model::navigation::Place;

/// Places for Back and Forward, and the request in flight.
#[derive(Default)]
pub struct NavState {
    pub(in crate::model::navigation) back: Vec<Place>,
    pub(in crate::model::navigation) forward: Vec<Place>,
    /// The latest request: a new one replaces it, and the dropped task drops the server request
    /// (which cancels it on the server).
    pub(crate) pending: Option<Task<()>>,
}
