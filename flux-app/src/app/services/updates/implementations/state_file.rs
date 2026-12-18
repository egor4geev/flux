use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::app::services::updates::{INTERVAL, LAUNCH_FLOOR, State};

// --- updates.json ---

pub(in crate::app::services::updates) fn parse_state(value: &Value) -> State {
    State {
        skipped: value["skipped"].as_str().map(str::to_string),
        last_check: value["last_check"].as_u64(),
        path: None,
    }
}

pub(in crate::app::services::updates) fn state_json(state: &State) -> Value {
    json!({ "skipped": state.skipped, "last_check": state.last_check })
}

/// `FLUX_UPDATES_FILE`, else next to `settings.json`; a scenario without the variable keeps
/// nothing (as it keeps no settings).
pub(in crate::app::services::updates) fn state_path_for(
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
    Some(flux_platform::paths::support_dir_in(std::path::Path::new(&home?)).join("updates.json"))
}

/// Through a temporary file and a `rename`: never half-written.
pub(in crate::app::services::updates) fn write_atomically(
    path: &Path,
    text: &str,
) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.flux-tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        std::fs::remove_file(&temp).ok();
    })
}

/// When the next automatic check is due (Unix seconds): a day after the last one, or an hour after
/// it at launch.
pub(in crate::app::services::updates) fn due(last_check: Option<u64>, launch: bool) -> u64 {
    let interval = if launch { LAUNCH_FLOOR } else { INTERVAL };
    last_check.map_or(0, |last| last.saturating_add(interval.as_secs()))
}

pub(in crate::app::services::updates) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::services::updates::Mode;
    use crate::base::settings;

    #[test]
    fn the_state_file_round_trips() {
        let state = State {
            skipped: Some("0.2.0".into()),
            last_check: Some(1_760_000_000),
            path: None,
        };
        assert_eq!(parse_state(&state_json(&state)), state);
        assert_eq!(parse_state(&json!({})), State::default());
        assert_eq!(
            parse_state(&json!({ "skipped": 3, "last_check": "x" })),
            State::default()
        );
    }

    #[test]
    fn the_state_file_lives_next_to_the_settings() {
        assert_eq!(
            state_path_for(None, false, Some("/Users/me".into())),
            Some(settings::support_file("/Users/me", "updates.json"))
        );
        assert_eq!(
            state_path_for(Some("/tmp/u.json".into()), true, None),
            Some(PathBuf::from("/tmp/u.json"))
        );
        assert_eq!(state_path_for(None, true, Some("/Users/me".into())), None);
    }

    #[test]
    fn a_launch_checks_unless_the_last_check_is_fresh() {
        let last = 1_760_000_000;
        assert_eq!(due(None, true), 0);
        assert_eq!(due(None, false), 0);
        // At launch: an hour after the last check, not a day.
        assert_eq!(due(Some(last), true), last + 60 * 60);
        // Afterwards: once a day.
        assert_eq!(due(Some(last), false), last + 24 * 60 * 60);
    }

    #[test]
    fn a_check_asked_for_outranks_the_daily_one() {
        assert!(Mode::Manual > Mode::Inline && Mode::Inline > Mode::Auto);
    }
}
