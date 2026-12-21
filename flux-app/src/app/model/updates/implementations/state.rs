use crate::app::services::updates::{read_state, state_path, write_atomically};
use serde_json::Value;

use crate::app::model::updates::{State, parse_state, state_json};

impl State {
    pub(in crate::app) fn load() -> State {
        let path = state_path();
        let mut state = path
            .as_deref()
            .and_then(read_state)
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|value| parse_state(&value))
            .unwrap_or_default();
        state.path = path;
        state
    }

    pub(in crate::app) fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let text = serde_json::to_string_pretty(&state_json(self)).unwrap_or_default();
        if let Err(error) = write_atomically(path, &text) {
            log::warn!("updates: can't write {}: {error}", path.display());
        }
    }
}
