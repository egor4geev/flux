use serde_json::Value;

use crate::app::services::updates::{
    State, parse_state, state_json, state_path_for, write_atomically,
};

impl State {
    pub(in crate::app::services::updates) fn load() -> State {
        let path = state_path_for(
            std::env::var_os("FLUX_UPDATES_FILE"),
            std::env::var_os("FLUX_SCENARIO").is_some(),
            flux_platform::paths::home().map(std::ffi::OsString::from),
        );
        let mut state = path
            .as_deref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|value| parse_state(&value))
            .unwrap_or_default();
        state.path = path;
        state
    }

    pub(in crate::app::services::updates) fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let text = serde_json::to_string_pretty(&state_json(self)).unwrap_or_default();
        if let Err(error) = write_atomically(path, &text) {
            log::warn!("updates: can't write {}: {error}", path.display());
        }
    }
}
