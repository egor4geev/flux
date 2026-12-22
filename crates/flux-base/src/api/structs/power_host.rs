use flux_plugin::claude_remote::{AwakeMode, SystemState};
use gpui::App;

use crate::api::PowerThermalLevel;

/// Platform power/sleep/thermal hooks registered by the application at startup so lower domains
/// (`agents`, `flows`) don't depend on `app::power`.
#[derive(Clone, Copy)]
pub struct PowerHost {
    pub set_awake: fn(&str, AwakeMode, &mut App),
    pub state: fn() -> SystemState,
    pub thermal_level: fn() -> PowerThermalLevel,
}
