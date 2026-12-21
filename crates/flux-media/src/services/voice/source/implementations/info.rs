use crate::services::voice::source::Info;

impl Info {
    /// The sound's samples.
    pub fn length(&self) -> u64 {
        self.end.saturating_sub(self.pre_skip)
    }
}
