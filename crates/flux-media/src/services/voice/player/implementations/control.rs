use crate::Playback;
use crate::services::voice::player::Control;

impl Control {
    pub(in crate::services::voice::player) fn position(&self) -> f64 {
        match (self.seek, &self.device) {
            (Some(seek), _) => seek,
            (None, Some(device)) if self.state == Playback::Playing => device.position(),
            _ => self.position,
        }
    }
}
