//! The recent emoji file location, reads and writes.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// Where the memory is kept: an explicit file, otherwise (outside a scenario) next to Flux's
/// other state.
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
    Some(flux_platform::paths::support_dir_in(&home).join("emoji-recent.json"))
}

/// Locate and read the file on the UI thread when the panel first asks for recent emoji.
pub(in crate::plugins) fn load() -> (Option<PathBuf>, Option<String>) {
    let path = store_path_for(
        std::env::var_os("FLUX_EMOJI_RECENT_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(OsString::from),
    );
    let text = path
        .as_deref()
        .and_then(|path| fs::read_to_string(path).ok());
    (path, text)
}

pub(in crate::plugins) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.flux-tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path).inspect_err(|_| {
        fs::remove_file(&temp).ok();
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_lives_next_to_the_other_state() {
        let file = store_path_for(Some("/tmp/x.json".into()), true, None);
        assert_eq!(file, Some(PathBuf::from("/tmp/x.json")));
        assert_eq!(store_path_for(None, true, Some("/home/a".into())), None);
        let path = store_path_for(None, false, Some("/home/a".into())).unwrap();
        assert!(path.ends_with("emoji-recent.json"));
    }

    #[test]
    fn writing_replaces_the_file_and_leaves_no_temporary_copy() {
        let dir = std::env::temp_dir().join(format!("flux-emoji-{}", std::process::id()));
        let path = dir.join("emoji-recent.json");
        write(&path, "{}").unwrap();
        let next = r#"{"recent":["🐱"],"tone":2}"#;
        write(&path, next).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), next);
        assert!(!path.with_extension("json.flux-tmp").exists());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
