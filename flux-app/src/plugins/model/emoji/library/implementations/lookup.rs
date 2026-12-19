use std::collections::HashMap;
use std::sync::OnceLock;

use crate::plugins::model::emoji::data;
use crate::plugins::model::emoji::library::{Category, Emoji, Tone};

/// The tones to choose from, none first.
pub const TONES: Tone = 6;

/// The circles of the tone choice: the emoji's yellow, then the five tones' swatches (content's
/// colors, as an avatar's — not the theme's).
const TONE_SWATCHES: [u32; TONES as usize] =
    [0xFFC83D, 0xF7DECE, 0xF3D2A2, 0xD5AB88, 0xAF7E57, 0x7C533E];

/// A tone's circle.
pub fn tone_swatch(tone: Tone) -> gpui::Hsla {
    gpui::rgb(TONE_SWATCHES[usize::from(tone.min(TONES - 1))]).into()
}

/// The categories in order.
pub fn categories() -> &'static [Category] {
    data::CATEGORIES
}

/// The emoji in `tone` (0 — none); one that takes no tones as it is.
pub fn with_tone(emoji: &Emoji, tone: Tone) -> &'static str {
    match (emoji.tones, tone) {
        (Some(index), 1..=5) => data::TONES[usize::from(index)][usize::from(tone - 1)],
        _ => emoji.text,
    }
}

/// The emoji of the table a text is, in any of its tones.
pub fn find(text: &str) -> Option<&'static Emoji> {
    static INDEX: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let mut index = HashMap::new();
        for (at, emoji) in data::EMOJI.iter().enumerate() {
            index.insert(emoji.text, at);
            if let Some(tones) = emoji.tones {
                for variant in data::TONES[usize::from(tones)] {
                    index.insert(variant, at);
                }
            }
        }
        index
    });
    index.get(text).map(|&at| &data::EMOJI[at])
}

/// A query's words as the table keeps its own: lowercased, "ё" as "е".
fn query_words(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .replace('ё', "е")
        .split(|c: char| c.is_whitespace() || c == ',' || c == ':')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// The emoji whose names or keywords (Russian and English) have words starting with each word of
/// the query: the names' matches first, then the keywords', each in the table's order. An empty
/// query finds nothing.
pub fn search(query: &str) -> Vec<&'static Emoji> {
    let words = query_words(query);
    if words.is_empty() {
        return Vec::new();
    }
    let mut named = Vec::new();
    let mut other = Vec::new();
    for emoji in data::EMOJI {
        let mut in_name = true;
        let found = words.iter().all(|word| {
            let mut hit = None;
            for (at, candidate) in emoji.words() {
                if candidate.starts_with(word.as_str()) {
                    let name = at < usize::from(emoji.name_words);
                    hit = Some(hit.unwrap_or(false) || name);
                    if name {
                        break;
                    }
                }
            }
            if hit == Some(false) {
                in_name = false;
            }
            hit.is_some()
        });
        if found {
            if in_name {
                named.push(emoji);
            } else {
                other.push(emoji);
            }
        }
    }
    named.extend(other);
    named
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::model::emoji::library::{parse, store_path_for};
    use std::path::PathBuf;

    fn texts(found: &[&Emoji]) -> Vec<&'static str> {
        found.iter().map(|emoji| emoji.text).collect()
    }

    #[test]
    fn the_categories_cover_the_table_in_order() {
        let categories = categories();
        assert_eq!(categories.len(), 8);
        assert_eq!(categories[0].title, "Smileys & People");
        assert_eq!(categories[7].title, "Flags");
        assert_eq!(categories[0].emoji()[0].text, "😀");
        for pair in categories.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
        assert_eq!(categories[7].end, data::EMOJI.len());
        // Fully qualified, no bare tones and no toned variants among them.
        assert!(data::EMOJI.iter().any(|emoji| emoji.text == "❤️"));
        assert!(!data::EMOJI.iter().any(|emoji| emoji.text == "❤"));
        assert!(!data::EMOJI.iter().any(|emoji| emoji.text == "🏻"));
        assert!(!data::EMOJI.iter().any(|emoji| emoji.text == "👍🏽"));
        assert!(categories[7].emoji().iter().any(|emoji| emoji.text == "🇷🇺"));
    }

    #[test]
    fn the_search_goes_by_russian_and_english_words() {
        let cats = texts(&search("кот"));
        assert!(cats.contains(&"🐱"), "{cats:?}");
        assert!(cats.contains(&"🐈"), "{cats:?}");
        let cats = texts(&search("cat"));
        assert!(cats.contains(&"🐱") && cats.contains(&"😺"), "{cats:?}");
        // A name's match before a keyword's: "cat face" before what is only tagged "cat".
        let face = cats.iter().position(|text| *text == "🐱").unwrap();
        let tagged = cats.iter().position(|text| *text == "🐅");
        assert!(tagged.is_none_or(|tagged| face < tagged), "{cats:?}");
        let hearts = texts(&search("сердце"));
        assert!(hearts.contains(&"❤️"), "{hearts:?}");
        let thumbs = texts(&search("thumbs"));
        assert_eq!(&thumbs[..2], ["👍", "👎"]);
        // Every word of the query, each a word's start; "ё" as "е"; case doesn't matter.
        assert_eq!(texts(&search("Thumbs Do")), ["👎"]);
        assert!(texts(&search("ёлка")).contains(&"🎄"));
        assert!(texts(&search("россия")).contains(&"🇷🇺"));
        assert!(search("  ").is_empty());
        assert!(search("qqqzzz").is_empty());
    }

    #[test]
    fn tones_go_to_those_that_take_them() {
        let thumbs = find("👍").unwrap();
        assert!(thumbs.tones.is_some());
        assert_eq!(with_tone(thumbs, 0), "👍");
        assert_eq!(with_tone(thumbs, 1), "👍🏻");
        assert_eq!(with_tone(thumbs, 5), "👍🏿");
        let cat = find("🐱").unwrap();
        assert!(cat.tones.is_none());
        assert_eq!(with_tone(cat, 3), "🐱");
        // A toned variant is found as its emoji.
        assert_eq!(find("👍🏽").unwrap().text, "👍");
        // People alike in a couple take the tone together.
        let hands = find("🧑‍🤝‍🧑").unwrap();
        assert_eq!(with_tone(hands, 2), "🧑🏼‍🤝‍🧑🏼");
    }

    #[test]
    fn the_memory_reads_what_it_knows() {
        let recent = parse(r#"{"recent": ["👍", "nope", "🐱", "👍🏽"], "tone": 3}"#);
        assert_eq!(texts(&recent.emoji), ["👍", "🐱"]);
        assert_eq!(recent.tone, 3);
        let broken = parse("{");
        assert!(broken.emoji.is_empty() && broken.tone == 0);
        assert_eq!(parse(r#"{"tone": 9}"#).tone, 0);
    }

    #[test]
    fn the_memory_lives_next_to_the_other_state() {
        let file = store_path_for(Some("/tmp/x.json".into()), true, None);
        assert_eq!(file, Some(PathBuf::from("/tmp/x.json")));
        assert_eq!(store_path_for(None, true, Some("/home/a".into())), None);
        let path = store_path_for(None, false, Some("/home/a".into())).unwrap();
        assert!(path.ends_with("emoji-recent.json"));
    }
}
