use flux_flow::{PowerProvider, PowerState, ThermalLevel};

use crate::base::api::PowerThermalLevel;
use crate::flows::services::host::{FlowPowerProvider, HostUiCommand};

impl PowerProvider for FlowPowerProvider {
    fn state(&self) -> PowerState {
        let thermal = match crate::base::power::thermal_level() {
            PowerThermalLevel::Nominal => ThermalLevel::Nominal,
            PowerThermalLevel::Fair => ThermalLevel::Fair,
            PowerThermalLevel::Serious => ThermalLevel::Serious,
            PowerThermalLevel::Critical => ThermalLevel::Critical,
        };
        PowerState {
            on_power: crate::base::power::state().on_power,
            thermal,
            free_disk_bytes: flux_platform::disk::free_disk_bytes(&self.storage_dir),
        }
    }

    fn set_keep_awake(&self, hold: bool) {
        let _ = self.ui_tx.unbounded_send(HostUiCommand::SetKeepAwake(hold));
    }
}
