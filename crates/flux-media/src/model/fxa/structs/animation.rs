use std::fs::File;
use std::sync::Mutex;
use std::time::Duration;

/// An animation file open for reading.
pub struct Animation {
    pub(in crate::model::fxa) file: Mutex<File>,
    pub(in crate::model::fxa) width: u32,
    pub(in crate::model::fxa) height: u32,
    pub(in crate::model::fxa) frame_duration: Duration,
    /// The frames' offsets, then the end of the last.
    pub(in crate::model::fxa) offsets: Vec<u32>,
}
