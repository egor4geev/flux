use std::sync::Arc;

use crate::services::voice::player::Shared;

/// A voice message open for playing. Dropping it stops the sound and closes the device.
pub struct VoicePlayer {
    pub(in crate::services::voice::player) shared: Arc<Shared>,
}
