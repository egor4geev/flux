//! Host-registered system power, sleep and thermal hooks (`app::power` installs them at startup).

use std::sync::OnceLock;

use flux_plugin::claude_remote::{AwakeMode, SystemState};
use gpui::App;

use crate::api::{PowerHost, PowerThermalLevel};

static HOST: OnceLock<PowerHost> = OnceLock::new();

/// Installs the application's power/sleep/thermal handlers.
pub fn register(host: PowerHost) {
    let _ = HOST.set(host);
}

/// Requests or releases a keep-awake assertion for `owner`.
pub fn set_awake(owner: &str, mode: AwakeMode, cx: &mut App) {
    if let Some(host) = HOST.get() {
        (host.set_awake)(owner, mode, cx);
    }
}

/// Current screen-lock and AC-power status (defaults to unlocked and on power before startup).
pub fn state() -> SystemState {
    match HOST.get() {
        Some(host) => (host.state)(),
        None => SystemState {
            screen_locked: false,
            on_power: true,
        },
    }
}

/// Current thermal pressure level (`Nominal` before startup or on platforms without thermal state).
pub fn thermal_level() -> PowerThermalLevel {
    HOST.get()
        .map_or(PowerThermalLevel::Nominal, |host| (host.thermal_level)())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe_when_unregistered() {
        let status = state();
        assert!(!status.screen_locked);
        assert!(status.on_power);
        assert_eq!(thermal_level(), PowerThermalLevel::Nominal);
    }
}
