use crate::ContextUsage;

impl ContextUsage {
    /// Fill fraction in `0.0..=1.0`.
    pub fn fraction(&self) -> f32 {
        if self.max == 0 {
            0.0
        } else {
            (self.used as f32 / self.max as f32).clamp(0.0, 1.0)
        }
    }
}
