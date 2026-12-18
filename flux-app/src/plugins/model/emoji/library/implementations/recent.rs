use std::ffi::OsString;
use std::fs;

use gpui::{App, Global};
use serde_json::json;

use crate::plugins::model::emoji::library::{
    Emoji, Recent, TONES, Tone, parse, store_path_for, write,
};

/// The panel's recent emoji, at most this many.
pub const MAX_RECENT: usize = 27;

impl Global for Recent {}

impl Recent {
    /// The memory, read from its file the first time it is asked for.
    pub fn get(cx: &mut App) -> &Recent {
        Self::load_once(cx);
        cx.global::<Recent>()
    }

    fn load_once(cx: &mut App) {
        if cx.has_global::<Recent>() {
            return;
        }
        let path = store_path_for(
            std::env::var_os("FLUX_EMOJI_RECENT_FILE"),
            std::env::var_os("FLUX_SCENARIO").is_some(),
            flux_platform::paths::home().map(OsString::from),
        );
        let mut recent = path
            .as_deref()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|text| parse(&text))
            .unwrap_or_default();
        recent.path = path;
        cx.set_global(recent);
    }

    /// An emoji was chosen: first among the recent ones, saved.
    pub fn chose(emoji: &'static Emoji, cx: &mut App) {
        Self::load_once(cx);
        let recent = cx.global_mut::<Recent>();
        recent.emoji.retain(|other| other.text != emoji.text);
        recent.emoji.insert(0, emoji);
        recent.emoji.truncate(MAX_RECENT);
        recent.save();
    }

    /// The skin tone was chosen: saved.
    pub fn set_tone(tone: Tone, cx: &mut App) {
        Self::load_once(cx);
        let recent = cx.global_mut::<Recent>();
        recent.tone = tone.min(TONES - 1);
        recent.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let text = json!({
            "recent": self.emoji.iter().map(|emoji| emoji.text).collect::<Vec<_>>(),
            "tone": self.tone,
        });
        if let Err(error) = write(path, &format!("{text:#}\n")) {
            eprintln!("flux: can't save {}: {error}", path.display());
        }
    }
}
