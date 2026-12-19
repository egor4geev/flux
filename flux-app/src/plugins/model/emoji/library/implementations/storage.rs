use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::plugins::model::emoji::library::{Emoji, MAX_RECENT, Recent, TONES, Tone, find};

// --- What the user chose lately ---

/// Where the memory is kept: an explicit file, otherwise (outside a scenario) next to Flux's
/// other state.
pub(in crate::plugins::model::emoji::library) fn store_path_for(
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

/// File → memory: emoji the table doesn't know are skipped, a broken file is an empty memory.
pub(in crate::plugins::model::emoji::library) fn parse(text: &str) -> Recent {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Recent::default();
    };
    let mut emoji: Vec<&'static Emoji> = Vec::new();
    for text in value["recent"].as_array().into_iter().flatten() {
        if let Some(found) = text.as_str().and_then(find)
            && !emoji.iter().any(|other| other.text == found.text)
        {
            emoji.push(found);
        }
    }
    emoji.truncate(MAX_RECENT);
    let tone = value["tone"]
        .as_u64()
        .and_then(|tone| Tone::try_from(tone).ok())
        .filter(|tone| *tone < TONES)
        .unwrap_or(0);
    Recent {
        emoji,
        tone,
        path: None,
    }
}

pub(in crate::plugins::model::emoji::library) fn write(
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
