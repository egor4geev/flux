use std::ops::Range;

use crate::model::params::Query;

/// Words longer than this are looked for without their last [`ENDING`] letters.
const WHOLE_WORD: usize = 5;

const ENDING: usize = 2;

/// A found beginning is marked with the rest of its word, when no more letters are left.
const TAIL: usize = 3;

impl Query {
    pub fn new(text: &str) -> Self {
        let stems = text
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .map(plain)
            .filter(|word| !word.is_empty())
            .map(|mut word| {
                if word.len() > WHOLE_WORD {
                    word.truncate(word.len() - ENDING);
                }
                word
            })
            .collect();
        Self { stems }
    }

    /// Nothing to look for.
    pub fn is_empty(&self) -> bool {
        self.stems.is_empty()
    }

    /// How well a thing with this name and hint answers: 0 — not at all, 1 — a word or two only in
    /// `more` (the page, the synonyms, the choices), 2 — all in the name and the hint, 3 — all in the
    /// name, 4 — the name begins with the first one.
    pub fn score(&self, label: &str, hint: &str, more: &[&str]) -> u8 {
        let Some(first) = self.stems.first() else {
            return 0;
        };
        let (label, hint) = (plain(label), plain(hint));
        let more: Vec<Vec<char>> = more.iter().map(|text| plain(text)).collect();
        let all = |found: &dyn Fn(&[char]) -> bool| self.stems.iter().all(|stem| found(stem));
        if all(&|stem| find(&label, stem, 0).is_some()) {
            return if label.starts_with(first) { 4 } else { 3 };
        }
        let near = |stem: &[char]| find(&label, stem, 0).or(find(&hint, stem, 0)).is_some();
        if all(&near) {
            return 2;
        }
        let far = |stem: &[char]| more.iter().any(|text| find(text, stem, 0).is_some());
        u8::from(all(&|stem| near(stem) || far(stem)))
    }

    /// The found parts of `text` in bytes, in order and apart from each other: a found beginning goes
    /// with its ending.
    pub fn marks(&self, text: &str) -> Vec<Range<usize>> {
        let letters = plain(text);
        // `plain` keeps a letter per letter, so a position in it is a position in the text.
        let starts: Vec<usize> = text
            .char_indices()
            .map(|(at, _)| at)
            .chain([text.len()])
            .collect();
        let mut found: Vec<(usize, usize)> = Vec::new();
        for stem in &self.stems {
            let mut from = 0;
            while let Some(at) = find(&letters, stem, from) {
                let end = at + stem.len();
                let tail = letters[end..]
                    .iter()
                    .take_while(|c| c.is_alphabetic())
                    .count();
                let whole = stem.len() > TAIL && tail <= TAIL;
                found.push((at, if whole { end + tail } else { end }));
                from = end;
            }
        }
        found.sort_unstable();
        let mut marks: Vec<Range<usize>> = Vec::new();
        for (from, to) in found {
            let (from, to) = (starts[from], starts[to]);
            match marks.last_mut() {
                Some(last) if from <= last.end => last.end = last.end.max(to),
                _ => marks.push(from..to),
            }
        }
        marks
    }
}

/// The text as it is compared: lowercase, "ё" as "е", a letter for a letter.
fn plain(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| match c.to_lowercase().next().unwrap_or(c) {
            'ё' => 'е',
            c => c,
        })
        .collect()
}

/// Where `stem` is in `text`, from the letter `from` on.
fn find(text: &[char], stem: &[char], from: usize) -> Option<usize> {
    text.get(from..)?
        .windows(stem.len())
        .position(|part| part == stem)
        .map(|at| from + at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked<'a>(query: &str, text: &'a str) -> Vec<&'a str> {
        Query::new(query)
            .marks(text)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn the_name_counts_more_than_the_hint_and_the_rest() {
        let score = |query: &str| {
            Query::new(query).score(
                "Режим разрешений",
                "Что агент делает без вопроса",
                &["Агенты › Claude Code", "доступ безопасность"],
            )
        };
        assert_eq!(score("режим"), 4);
        assert_eq!(score("разрешения"), 3);
        assert_eq!(score("агент"), 2);
        assert_eq!(score("вопросы разрешения"), 2);
        assert_eq!(score("безопасность"), 1);
        // Words from different places.
        assert_eq!(score("claude разрешения"), 1);
        assert_eq!(score("claude шрифт"), 0);
        assert_eq!(score("  "), 0);
        assert!(Query::new(" , ").is_empty());
    }

    #[test]
    fn endings_case_and_yo_dont_matter() {
        assert_eq!(Query::new("Тёмная").score("тема темная", "", &[]), 3);
        assert_eq!(
            Query::new("PERMISSIONS").score("Permission mode", "", &[]),
            4
        );
        // A short word is looked for as it is.
        assert_eq!(Query::new("темы").score("Тема", "", &[]), 0);
    }

    #[test]
    fn marks_are_whole_words_in_the_text_as_it_is_written() {
        assert_eq!(marked("разрешения", "Режим разрешений"), ["разрешений"]);
        assert_eq!(marked("темная", "Тёмная тема"), ["Тёмная"]);
        assert_eq!(marked("код", "Шрифт кода и подсветка кода"), ["код", "код"]);
        // Two words next to each other are two marks, one inside another is one.
        assert_eq!(marked("шрифт рифт", "Шрифт кода"), ["Шрифт"]);
        assert!(marked("окно", "Шрифт кода").is_empty());
        assert!(marked("", "Шрифт кода").is_empty());
        // A letter that is longer in lowercase moves nothing.
        assert_eq!(marked("icons", "İİ Icons 🎨 icons"), ["Icons", "icons"]);
    }
}
