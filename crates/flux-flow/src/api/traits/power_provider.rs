use crate::api::PowerState;

/// System power, thermal, disk, and sleep-assertion interface (`app/power.rs` in `flux-app`).
pub trait PowerProvider: Send + Sync {
    fn state(&self) -> PowerState;
    fn set_keep_awake(&self, hold: bool);
}
