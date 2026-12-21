//! Contexts live in their own file, `~/Library/Application Support/flux/contexts.json`
//! (`FLUX_CONTEXTS_FILE`; in a scenario without it — in memory only), by project: an older Flux
//! rewrites `projects.json` from its own structure and would drop them there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde_json::{Value, json};

pub(in crate::project) fn store_path() -> Option<PathBuf> {
    store_path_for(
        std::env::var_os("FLUX_CONTEXTS_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Where the contexts are kept: an explicit file, otherwise (outside a scenario) Application
/// Support.
fn store_path_for(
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
    Some(flux_platform::paths::support_dir_in(&home).join("contexts.json"))
}

/// The file as JSON; missing or broken — an empty object.
pub(in crate::project) fn read(file: &Path) -> Value {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return json!({}),
        Err(error) => {
            eprintln!("flux: {}: {error}", file.display());
            return json!({});
        }
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => json!({}),
    }
}

/// Written whole through a temporary file next to it.
pub(in crate::project) fn write(file: &Path, value: &Value) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    let temp = file.with_extension("json.tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::task_contexts::{Saved, context_json, key, parse_list, saved};

    #[test]
    fn a_project_keeps_its_contexts_newest_first() {
        let dir = std::env::temp_dir().join(format!("flux-contexts-{}", std::process::id()));
        let file = dir.join("contexts.json");
        let _ = fs::remove_file(&file);
        let root = Path::new("/p");
        let other = Path::new("/q");
        // The store writes where the file says, as the app does with FLUX_CONTEXTS_FILE.
        let put_in = |root: &Path, saved: Saved| {
            let mut value = read(&file);
            let mut list = parse_list(&value["projects"][key(root)]);
            list.retain(|known| known.key != saved.key);
            list.insert(0, saved);
            value["projects"][key(root)] = Value::Array(list.iter().map(context_json).collect());
            write(&file, &value).unwrap();
        };
        put_in(root, saved("user:old", 10));
        put_in(root, saved("plugin:flux.yandex:TRACK-1", 20));
        put_in(other, saved("user:elsewhere", 30));
        put_in(root, saved("user:old", 40));
        let value = read(&file);
        let mut list = parse_list(&value["projects"][key(root)]);
        list.sort_by_key(|saved| std::cmp::Reverse(saved.saved_at));
        let keys: Vec<_> = list.iter().map(|saved| saved.key.as_str()).collect();
        assert_eq!(keys, vec!["user:old", "plugin:flux.yandex:TRACK-1"]);
        assert_eq!(parse_list(&value["projects"][key(other)]).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_is_explicit_or_in_application_support() {
        let home = Some(OsString::from("/Users/u"));
        assert_eq!(
            store_path_for(Some("/tmp/c.json".into()), true, home.clone()),
            Some(PathBuf::from("/tmp/c.json"))
        );
        assert_eq!(store_path_for(None, true, home.clone()), None);
        assert_eq!(
            store_path_for(None, false, home),
            Some(crate::base::settings::support_file(
                "/Users/u",
                "contexts.json"
            ))
        );
    }
}
