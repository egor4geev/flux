//! The config overrides that keep a hidden session's thread off the disk.

use std::path::Path;

use serde_json::{Map, Value, json};

/// Codex features that write conversation-derived data under `CODEX_HOME`.
pub(in crate::services::private) const DISABLED_FEATURES: [&str; 4] = [
    "memories",
    "memory_tool",
    "shell_snapshot",
    "image_generation",
];

/// Thread-level `config` overrides for a hidden session, as dotted keys so the user's other
/// `[features]` and `[memories]` settings are not replaced.
pub fn thread_config_overrides() -> Map<String, Value> {
    let mut config = Map::new();
    for feature in DISABLED_FEATURES {
        config.insert(format!("features.{feature}"), json!(false));
    }
    config.insert("memories.generate_memories".into(), json!(false));
    config.insert("memories.use_memories".into(), json!(false));
    config.insert("history.persistence".into(), json!("none"));
    config
}

/// Merges [`thread_config_overrides`] into `thread/start` params.
pub fn apply_thread_config(params: &mut Value) {
    let Some(object) = params.as_object_mut() else {
        return;
    };
    let config = object
        .entry("config")
        .or_insert_with(|| Value::Object(Map::new()));
    if !config.is_object() {
        *config = Value::Object(Map::new());
    }
    if let Some(config) = config.as_object_mut() {
        // A nested `features` table would replace the process's `--disable` list (measured on
        // Codex CLI 0.178), so fold it into dotted keys first.
        if let Some(Value::Object(features)) = config.remove("features") {
            for (key, value) in features {
                config.insert(format!("features.{key}"), value);
            }
        }
        config.extend(thread_config_overrides());
    }
}

/// A TOML basic string for a `-c key=value` override.
pub(in crate::services::private) fn toml_string(path: &Path) -> String {
    Value::String(path.to_string_lossy().into_owned()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::private::PrivateSession;

    #[test]
    fn args_and_thread_config_turn_off_disk_writers() {
        let root = tempfile::tempdir().expect("tempdir");
        let session = PrivateSession::create_in(root.path()).expect("dir");
        let args = session.app_server_args().join(" ");
        assert!(args.contains(&format!(
            "sqlite_home={}",
            toml_string(&session.dir().join("sqlite"))
        )));
        assert!(args.contains("log_dir="));
        for feature in DISABLED_FEATURES {
            assert!(args.contains(&format!("--disable {feature}")));
        }
        assert_eq!(session.env()[0].0, "CODEX_SQLITE_HOME");

        let mut params = json!({
            "ephemeral": true,
            "config": { "features": { "image_generation": false }, "mcp_servers": {} },
        });
        apply_thread_config(&mut params);
        let config = params["config"].as_object().expect("config");
        assert!(config.get("features").is_none());
        assert_eq!(config["features.shell_snapshot"], false);
        assert_eq!(config["features.memories"], false);
        assert_eq!(config["features.image_generation"], false);
        assert_eq!(config["history.persistence"], "none");
        assert!(config.contains_key("mcp_servers"));
    }
}
