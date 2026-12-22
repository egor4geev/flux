use crate::api::{PowerState, ThermalLevel};

impl Default for PowerState {
    fn default() -> Self {
        Self {
            on_power: true,
            thermal: ThermalLevel::Nominal,
            free_disk_bytes: None,
        }
    }
}
