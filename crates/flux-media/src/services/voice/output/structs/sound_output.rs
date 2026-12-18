use std::sync::Arc;

use crate::services::voice::output::Shared;

/// The sound device, open while it lives.
pub(crate) struct Output {
    pub(in crate::services::voice::output) stream: cpal::Stream,
    pub shared: Arc<Shared>,
    /// The device's sample rate.
    pub rate: u32,
}
