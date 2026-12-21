use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LimitWindow {
    /// Used fraction in `0.0..=1.0` (`1.0 - remaining_fraction` for APIs reporting remaining quota).
    pub utilization: f32,
    pub resets_at: SystemTime,
}
