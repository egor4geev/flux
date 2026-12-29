use std::path::{Path, PathBuf};

use gpui::App;

use crate::base::settings;
use crate::welcome::ui::whats_new::{RUNNING, all_notes, notes_of_minor, parse_version};

// --- After an update ---

/// At startup: Flux runs a newer minor version than the one that ran last, that version has notes
/// and What's New is on — it shows. The running version is written down either way, so the notes
/// show once; on the first launch (no record yet) there is nothing to tell.
pub fn after_update(cx: &mut App) -> bool {
    let Some(path) = last_version_path(
        std::env::var_os("FLUX_LAST_VERSION_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    ) else {
        return false;
    };
    let recorded = std::fs::read_to_string(&path)
        .ok()
        .map(|text| text.trim().to_string());
    if let Some(old) = recorded
        .as_deref()
        .and_then(|v| flux_update::Version::parse(v).ok())
        && flux_update::is_newer(&flux_update::current_version(), &old)
    {
        flux_base::telemetry::record(flux_base::telemetry::Metric::UpdateApplied);
    }
    if recorded.as_deref() != Some(RUNNING)
        && let Err(error) = write_atomically(&path, RUNNING)
    {
        log::warn!("what's new: can't write {}: {error}", path.display());
    }
    let has_notes = notes_of_minor(&all_notes(), RUNNING).is_some();
    should_show(
        RUNNING,
        recorded.as_deref(),
        has_notes,
        settings::welcome(cx).whats_new,
    )
}

/// What's New shows: the running version is a newer minor (or major) one than `recorded`, it has
/// notes, and What's New is on. No record — the first launch, or a Flux from before the record
/// existed — shows nothing; a patch or a downgrade neither.
fn should_show(running: &str, recorded: Option<&str>, has_notes: bool, enabled: bool) -> bool {
    let minor = |version: &str| parse_version(version).map(|(major, minor, _)| (major, minor));
    let newer = match (minor(running), recorded.and_then(minor)) {
        (Some(now), Some(before)) => now > before,
        _ => false,
    };
    newer && has_notes && enabled
}

/// Where the last version is written: `FLUX_LAST_VERSION_FILE`, else next to `settings.json`; a
/// scenario without the variable keeps nothing (as it keeps no settings).
fn last_version_path(
    explicit: Option<std::ffi::OsString>,
    scenario: bool,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if let Some(file) = explicit.filter(|file| !file.is_empty()) {
        return Some(file.into());
    }
    if scenario {
        return None;
    }
    Some(flux_platform::paths::support_dir_in(std::path::Path::new(&home?)).join("last-version"))
}

/// Through a temporary file and a `rename`: a Flux quitting halfway leaves the old record whole.
fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&temp, format!("{text}\n"))?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        std::fs::remove_file(&temp).ok();
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_major_and_minor() {
        assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_version("v0.2.3"), Some((0, 2, 3)));
        assert_eq!(parse_version("0.2.0-beta.1"), Some((0, 2, 0)));
        assert_eq!(parse_version("1.4"), Some((1, 4, 0)));
        assert_eq!(parse_version("one"), None);
        // A newer minor or major with notes shows, once enabled.
        assert!(should_show("0.2.0", Some("0.1.0"), true, true));
        assert!(should_show("1.0.0", Some("0.9.4"), true, true));
        assert!(should_show("0.2.0", Some("0.1.9\n"), true, true));
        // A patch, the same version, a downgrade, no notes, turned off: nothing.
        assert!(!should_show("0.2.1", Some("0.2.0"), true, true));
        assert!(!should_show("0.2.0", Some("0.2.0"), true, true));
        assert!(!should_show("0.1.0", Some("0.2.0"), true, true));
        assert!(!should_show("0.2.0", Some("0.1.0"), false, true));
        assert!(!should_show("0.2.0", Some("0.1.0"), true, false));
        // No record — the first launch, or a Flux from before the record: nothing to tell.
        assert!(!should_show("0.2.0", None, true, true));
        // A beta of the next minor is that minor.
        assert!(should_show("0.2.0-beta.2", Some("0.1.0"), true, true));
    }

    #[test]
    fn the_record_lives_next_to_the_settings_unless_told_otherwise() {
        let home = Some("/Users/someone".into());
        assert_eq!(
            last_version_path(None, false, home.clone()),
            Some(crate::base::settings::support_file(
                "/Users/someone",
                "last-version"
            ))
        );
        assert_eq!(
            last_version_path(Some("/tmp/x".into()), true, home.clone()),
            Some(PathBuf::from("/tmp/x"))
        );
        // A scenario without the variable keeps nothing.
        assert_eq!(last_version_path(None, true, home), None);
        assert_eq!(last_version_path(Some("".into()), true, None), None);
    }

    #[test]
    fn the_record_is_written_whole() {
        let dir = std::env::temp_dir().join(format!("flux-whats-new-{}", std::process::id()));
        let path = dir.join("nested").join("last-version");
        write_atomically(&path, "0.1.0").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "0.1.0\n");
        write_atomically(&path, "0.2.0").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "0.2.0");
        // No temporary file is left behind.
        let left: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left.len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }
}
