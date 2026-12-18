use crate::api::ThermalLevel;

/// Current power, thermal, and disk snapshot for resource budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerState {
    /// `true` on AC adapter (or desktop), `false` on battery.
    pub on_power: bool,
    pub thermal: ThermalLevel,
    /// Free disk bytes on the target project volume (`None` if unknown).
    pub free_disk_bytes: Option<u64>,
}
