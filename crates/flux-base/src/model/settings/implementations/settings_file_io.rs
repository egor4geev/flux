//! The settings file: where it is, reading it at start and again, saving it.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use gpui::App;

use crate::model::settings::{FileError, Reload, Settings, outdated, parse_file, to_json};

/// [`FileError::message`] of a file that is valid JSON, but not an object (the windows show it
/// translated).
pub const NOT_AN_OBJECT: &str = "The settings must be a JSON object";

/// Flux started without `settings.json` (part 10.7): the first launch — the welcome guide opens.
static FIRST_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// This is the first launch: there was no `settings.json` when Flux started (a scenario without
/// `FLUX_SETTINGS_FILE` has no file at all — never a first launch).
pub fn first_run() -> bool {
    FIRST_RUN.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn init(cx: &mut App) {
    let path = store_path_for(
        std::env::var_os("FLUX_SETTINGS_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
    // Watched and opened in a tab: the same path wherever the current directory is.
    .map(|path| std::path::absolute(&path).unwrap_or(path));
    // A broken file gives the defaults, but stays as it is (the windows tell about it).
    let mut settings = initial(path.as_deref(), Settings::default);
    let first = path.as_deref().is_some_and(|path| !path.exists());
    FIRST_RUN.store(first, std::sync::atomic::Ordering::Relaxed);
    settings.path = path;
    cx.set_global(settings);
}

fn initial(path: Option<&Path>, defaults: impl FnOnce() -> Settings) -> Settings {
    match path.map(read_file) {
        Some(Err(error)) => Settings {
            error: Some(error),
            share_usage: false,
            ..defaults()
        },
        Some(Ok(settings)) => settings,
        None => defaults(),
    }
}

/// Reads `settings.json` again (part 10.5: it changed on disk — saved in a tab of Flux, edited by
/// another program, written by Flux itself). Valid settings replace those in use (observers of
/// the [`Settings`] global hear of it); a broken file leaves them and blocks writing.
pub fn reload(cx: &mut App) -> Reload {
    let Some(path) = cx.try_global::<Settings>().and_then(|s| s.path.clone()) else {
        return Reload::Unchanged;
    };
    let current = cx.global::<Settings>();
    match read_file(&path) {
        Err(error) => {
            let new = current.error.as_ref() != Some(&error);
            if new {
                cx.global_mut::<Settings>().error = Some(error.clone());
            }
            Reload::Invalid { error, new }
        }
        Ok(mut settings) => {
            settings.path = Some(path);
            if *current == settings {
                return Reload::Unchanged;
            }
            let old = std::mem::replace(cx.global_mut::<Settings>(), settings);
            let fixed = old.error.is_some();
            Reload::Changed {
                old: Box::new(old),
                fixed,
            }
        }
    }
}

/// The settings of the file at `path`: a missing file — the defaults.
fn read_file(path: &Path) -> Result<Settings, FileError> {
    match fs::read_to_string(path) {
        Ok(text) => parse_file(&text),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(err) => Err(FileError {
            message: err.to_string(),
            line: 0,
            column: 0,
        }),
    }
}

/// Where the settings are saved (`settings.json`); `None` — kept in memory only (a scenario).
pub fn file_path(cx: &App) -> Option<PathBuf> {
    cx.try_global::<Settings>()
        .and_then(|settings| settings.path.clone())
}

/// What is wrong with `settings.json` while it can't be read (part 10.5).
pub fn file_error(cx: &App) -> Option<FileError> {
    cx.try_global::<Settings>()
        .and_then(|settings| settings.error.clone())
}

/// Whether the file is still as an older Flux left it: what it says isn't quite what is in use
/// (`settings_migration`). A missing or a broken file isn't.
pub fn file_outdated(cx: &App) -> bool {
    file_path(cx).is_some_and(|path| outdated_at(&path))
}

fn outdated_at(path: &Path) -> bool {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .is_some_and(|raw| outdated(&raw))
}

/// Writes the settings in use to the file now (it is about to be opened in a tab, and isn't there
/// yet or is an older Flux's).
pub fn save_file(cx: &App) {
    if let Some(settings) = cx.try_global::<Settings>() {
        save(settings);
    }
}

pub(in crate::model::settings) fn save(settings: &Settings) {
    // A file the user broke stays as it is until they fix it (part 10.5).
    if settings.error.is_some() {
        return;
    }
    if let Some(path) = &settings.path
        && let Err(err) = write(path, &to_json(settings))
    {
        eprintln!("flux: can't save settings to {}: {err}", path.display());
    }
}

fn store_path_for(
    explicit: Option<OsString>,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(file) = explicit.filter(|file| !file.is_empty()) {
        return Some(file.into());
    }
    if scenario {
        return None;
    }
    Some(flux_platform::paths::support_dir_in(std::path::Path::new(&home?)).join("settings.json"))
}

/// A file of the support folder of a user whose home is `home`, as each system writes it: what the
/// tests of the files kept there expect.
pub fn support_file(home: &str, name: &str) -> PathBuf {
    if cfg!(target_os = "macos") {
        PathBuf::from(format!("{home}/Library/Application Support/flux/{name}"))
    } else if cfg!(windows) {
        PathBuf::from(format!(r"{home}\AppData\Local\Flux\{name}"))
    } else {
        PathBuf::from(format!("{home}/.local/share/flux/{name}"))
    }
}

/// Through a temporary file and a `rename`: the file is never left half-written.
pub(in crate::model::settings) fn write(path: &Path, text: &str) -> std::io::Result<()> {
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
    fn the_file_is_in_application_support_unless_given() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            store_path_for(None, false, home.clone()),
            Some(support_file("/Users/me", "settings.json"))
        );
        assert_eq!(store_path_for(None, true, home.clone()), None);
        assert_eq!(
            store_path_for(Some("/tmp/s.json".into()), true, home),
            Some(PathBuf::from("/tmp/s.json"))
        );
    }

    #[test]
    fn a_broken_file_is_an_error_with_its_place() {
        let error =
            parse_file("{\n  \"git\": {\n    \"update_method\": \"merge\"\n  \n}").unwrap_err();
        assert_eq!(error.line, 5);
        assert!(error.message.contains("EOF"), "{}", error.message);
        assert!(!error.message.contains(" at line "), "{}", error.message);
        let error = parse_file("{ \"a\": 1, }").unwrap_err();
        assert_eq!((error.line, error.column), (1, 11));
        assert_eq!(
            parse_file("[1, 2]").unwrap_err().message,
            NOT_AN_OBJECT.to_string()
        );
        // An empty file is the defaults (the user cleared it).
        assert_eq!(parse_file("").unwrap(), Settings::default());
        assert_eq!(parse_file(" \n").unwrap(), Settings::default());
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("flux-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, "{ broken").unwrap();
        let error = read_file(&path).unwrap_err();
        let settings = Settings {
            error: Some(error),
            path: Some(path.clone()),
            ..Settings::default()
        };
        save(&settings);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ broken");
        // Fixed, it is written again.
        let settings = Settings {
            path: Some(path.clone()),
            ..Settings::default()
        };
        save(&settings);
        assert_eq!(read_file(&path).unwrap(), Settings::default());
        // A missing file is the defaults.
        assert_eq!(
            read_file(&dir.join("none.json")).unwrap(),
            Settings::default()
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_file_of_an_older_flux_is_told_until_it_is_written() {
        let dir = std::env::temp_dir().join(format!("flux-outdated-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        assert!(!outdated_at(&path));
        for (text, old) in [
            ("", false),
            ("{}", false),
            ("{ broken", false),
            ("[1]", false),
        ] {
            fs::write(&path, text).unwrap();
            assert_eq!(outdated_at(&path), old, "{text}");
        }
        fs::write(&path, r#"{"appearance": {"theme": "Flux Day"}}"#).unwrap();
        // Reading it leaves the file alone.
        let read = read_file(&path).unwrap();
        assert!(outdated_at(&path));
        save(&Settings {
            path: Some(path.clone()),
            ..read.clone()
        });
        assert!(!outdated_at(&path));
        assert_eq!(read_file(&path).unwrap(), read);
        fs::remove_dir_all(&dir).ok();
    }
    #[test]
    fn broken_settings_disable_usage_with_release_defaults() -> anyhow::Result<()> {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::write(&path, r#"{"share_usage":false,}"#)?;
        let settings = initial(Some(&path), || Settings {
            share_usage: true,
            ..Default::default()
        });
        fs::remove_file(path)?;
        assert!(settings.error.is_some());
        assert!(!settings.share_usage);
        Ok(())
    }
}
