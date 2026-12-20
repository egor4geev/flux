use serde_json::Value;

use crate::plugins::model::emoji::library::{Emoji, MAX_RECENT, Recent, TONES, Tone, find};

// --- What the user chose lately ---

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
