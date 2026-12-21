use flux_flow::{PowerProvider, PowerState, ThermalLevel};

use crate::services::host::{FlowPowerProvider, HostUiCommand};
use flux_base::api::PowerThermalLevel;

impl PowerProvider for FlowPowerProvider {
    fn state(&self) -> PowerState {
        let thermal = match flux_base::power::thermal_level() {
            PowerThermalLevel::Nominal => ThermalLevel::Nominal,
            PowerThermalLevel::Fair => ThermalLevel::Fair,
            PowerThermalLevel::Serious => ThermalLevel::Serious,
            PowerThermalLevel::Critical => ThermalLevel::Critical,
        };
        PowerState {
            on_power: flux_base::power::state().on_power,
            thermal,
            free_disk_bytes: flux_platform::disk::free_disk_bytes(&self.storage_dir),
        }
    }

    fn set_keep_awake(&self, hold: bool) {
        let _ = self.ui_tx.unbounded_send(HostUiCommand::SetKeepAwake(hold));
    }
}
