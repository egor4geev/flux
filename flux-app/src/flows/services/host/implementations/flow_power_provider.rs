use flux_flow::{PowerProvider, PowerState};

use crate::flows::services::host::{FlowPowerProvider, HostUiCommand};

impl PowerProvider for FlowPowerProvider {
    fn state(&self) -> PowerState {
        PowerState {
            on_power: crate::app::power::state().on_power,
            thermal: crate::app::power::thermal_level(),
            free_disk_bytes: flux_platform::disk::free_disk_bytes(&self.storage_dir),
        }
    }

    fn set_keep_awake(&self, hold: bool) {
        let _ = self.ui_tx.unbounded_send(HostUiCommand::SetKeepAwake(hold));
    }
}
