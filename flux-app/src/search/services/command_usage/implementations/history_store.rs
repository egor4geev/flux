use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::search::services::command_usage::Usage;

/// Where the memory is stored: an explicit file, otherwise (outside a scenario) Application
/// Support.
pub(in crate::search::services::command_usage) fn store_path_for(
    file: Option<OsString>,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(file) = file.filter(|file| !file.is_empty()) {
        return Some(file.into());
    }
    if scenario {
        return None;
    }
    let home = PathBuf::from(home?);
    Some(flux_platform::paths::support_dir_in(&home).join("command-usage.json"))
}

pub(in crate::search::services::command_usage) fn load(path: &Path) -> HashMap<String, Usage> {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(error) => {
            eprintln!("flux: {}: {error}", path.display());
            HashMap::new()
        }
    }
}

/// File → memory; entries that aren't well-formed are skipped, a broken file is an empty memory.
pub(in crate::search::services::command_usage) fn parse(text: &str) -> HashMap<String, Usage> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return HashMap::new();
    };
    let Some(commands) = value["commands"].as_object() else {
        return HashMap::new();
    };
    commands
        .iter()
        .filter_map(|(key, usage)| {
            let count = u32::try_from(usage["count"].as_u64()?).ok()?;
            let last_used = usage["last_used"].as_u64()?;
            let rank = usage["rank"]
                .as_f64()
                .filter(|rank| rank.is_finite() && *rank >= 0.)?;
            (!key.is_empty()).then(|| {
                (
                    key.clone(),
                    Usage {
                        count,
                        last_used,
                        rank,
                    },
                )
            })
        })
        .collect()
}

pub(in crate::search::services::command_usage) fn to_json(
    commands: &HashMap<String, Usage>,
) -> String {
    // Sorted by key: the file changes only where the usage did.
    let mut keys: Vec<&String> = commands.keys().collect();
    keys.sort();
    let entries: Map<String, Value> = keys
        .into_iter()
        .map(|key| {
            let usage = &commands[key];
            // The rank to a thousandth: enough to rank by, and the file stays readable.
            let rank = (usage.rank * 1000.).round() / 1000.;
            (
                key.clone(),
                json!({ "count": usage.count, "last_used": usage.last_used, "rank": rank }),
            )
        })
        .collect();
    let value = json!({ "commands": entries });
    serde_json::to_string_pretty(&value).unwrap_or_default() + "\n"
}

/// Through a temporary file and a `rename`: the file is never left half-written.
pub(in crate::search::services::command_usage) fn write(
    path: &Path,
    text: &str,
) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.flux-tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path).inspect_err(|_| {
        fs::remove_file(&temp).ok();
    })
}
