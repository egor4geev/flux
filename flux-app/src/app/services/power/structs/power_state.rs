use std::collections::HashMap;

use flux_plugin::claude_remote::AwakeMode;

#[derive(Default)]
pub(in crate::app::services::power) struct Power {
    /// What each plugin asked for.
    pub(in crate::app::services::power) awake: HashMap<String, AwakeMode>,
    pub(in crate::app::services::power) locked: bool,
    pub(in crate::app::services::power) on_power: Option<bool>,
    /// The computer is held awake now.
    pub(in crate::app::services::power) held: bool,
}
