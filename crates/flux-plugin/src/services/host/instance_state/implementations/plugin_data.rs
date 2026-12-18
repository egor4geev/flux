//! The plugin's storage and its settings.

use serde_json::Value;

use crate::api::bindings::flux::plugin::{settings, storage};
use crate::runtime::{HostCall, State};

impl storage::Host for State {
    fn get(&mut self, key: String) -> Option<String> {
        match self.host.storage().get(&key)? {
            Value::String(value) => Some(value.clone()),
            other => Some(other.to_string()),
        }
    }

    fn set(&mut self, key: String, value: Option<String>) {
        let storage = self.host.storage();
        match value {
            Some(value) => {
                storage.insert(key, Value::String(value));
            }
            None => {
                storage.remove(&key);
            }
        }
        self.host.save_storage();
    }

    fn data_dir(&mut self) -> String {
        self.host.data_dir.to_string_lossy().into_owned()
    }
}

impl settings::Host for State {
    fn get(&mut self, key: String) -> Option<String> {
        let host = &self.host;
        let spec = host.entry.manifest.setting(&key);
        if spec.is_some_and(|spec| !spec.kind.has_value()) {
            return None;
        }
        host.settings
            .get(&key)
            .or(spec.map(|spec| &spec.default))
            .map(Value::to_string)
    }

    fn set(&mut self, key: String, value: Option<String>) -> Result<(), String> {
        let Some(spec) = self.host.entry.manifest.setting(&key) else {
            return Err(format!("settings.set: \"{key}\" isn't in flux-plugin.toml"));
        };
        if !spec.kind.has_value() {
            return Err(format!("settings.set: \"{key}\" has no value"));
        }
        let value = match value {
            Some(text) => {
                let value = serde_json::from_str::<Value>(&text)
                    .map_err(|err| format!("settings.set: \"{key}\": not JSON: {err}"))?;
                spec.check_value(&value)
                    .map_err(|err| format!("settings.set: \"{key}\": {err}"))?;
                Some(value)
            }
            None => None,
        };
        // As the window stores it: a value equal to the default isn't kept.
        let value = value.filter(|value| *value != spec.default);
        match &value {
            Some(value) => self.host.settings.insert(key.clone(), value.clone()),
            None => self.host.settings.remove(&key),
        };
        self.host.call(HostCall::SetSetting { key, value });
        Ok(())
    }

    fn set_status(&mut self, key: String, status: Option<settings::SettingStatus>) {
        let manifest = &self.host.entry.manifest;
        if !manifest
            .setting(&key)
            .is_some_and(|spec| spec.kind == crate::manifest::SettingKind::Status)
        {
            self.host.warn(&format!(
                "settings.set-status: \"{key}\" isn't a status in flux-plugin.toml"
            ));
            return;
        }
        self.host.call(HostCall::SetSettingStatus { key, status });
    }
}
