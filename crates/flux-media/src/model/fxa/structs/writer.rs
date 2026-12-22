use std::path::PathBuf;
use std::time::Duration;

/// Writes an animation: frames one by one, the file at [`Writer::finish`].
pub struct Writer {
    pub(in crate::model::fxa) path: PathBuf,
    pub(in crate::model::fxa) width: u32,
    pub(in crate::model::fxa) height: u32,
    pub(in crate::model::fxa) frame_duration: Duration,
    pub(in crate::model::fxa) blocks: Vec<Vec<u8>>,
}
