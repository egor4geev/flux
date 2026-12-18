use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::App;

use crate::search::services::command_usage::{CommandUsage, load, store_path_for};

pub fn init(cx: &mut App) {
    let path = store_path_for(
        std::env::var_os("FLUX_COMMAND_USAGE_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    );
    let commands = path.as_deref().map(load).unwrap_or_default();
    cx.set_global(CommandUsage { commands, path });
}

/// The command `key` was chosen in the palette: remembered and saved.
pub fn record(key: &str, cx: &mut App) {
    let store = cx.default_global::<CommandUsage>();
    store.record(key, now());
    store.save();
}

/// The frecency of every remembered command, now: what the palette ranks by while it is open.
pub fn frecencies(cx: &App) -> HashMap<String, f64> {
    let now = now();
    cx.try_global::<CommandUsage>()
        .map(|store| {
            store
                .commands
                .iter()
                .map(|(key, usage)| (key.clone(), usage.frecency(now)))
                .collect()
        })
        .unwrap_or_default()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
