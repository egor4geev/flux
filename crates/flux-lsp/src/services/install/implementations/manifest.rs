use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

pub(in crate::services::install) fn write_manifest(
    dir: &Path,
    manifest: Value,
) -> Result<(), String> {
    let mut manifest = manifest;
    let installed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    manifest["installed_at"] = json!(installed);
    let text = serde_json::to_string_pretty(&manifest).map_err(|err| err.to_string())?;
    fs::write(dir.join("install.json"), text).map_err(|err| err.to_string())
}
