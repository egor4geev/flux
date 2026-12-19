use crate::base::model::icon_themes::{Entry, Rules};

impl Rules {
    /// The entry by the name itself: exact, a pattern, a prefix — not by an extension.
    pub(in crate::base::model::icon_themes) fn by_name(&self, lower: &str) -> Option<&Entry> {
        if let Some(entry) = self.file_names.get(lower) {
            return Some(entry);
        }
        if let Some((_, entry)) = self
            .patterns
            .iter()
            .filter(|(pattern, _)| flux_platform::glob::glob_matches(pattern, lower))
            .max_by_key(|(pattern, _)| pattern.chars().count())
        {
            return Some(entry);
        }
        self.prefixes
            .iter()
            .find(|(prefix, _)| lower.starts_with(prefix.as_str()))
            .map(|(_, entry)| entry)
    }

    /// The longest extension of the name the rules have: `types.d.ts` → `d.ts`, then `ts`.
    pub(in crate::base::model::icon_themes) fn extension(&self, lower: &str) -> Option<&Entry> {
        if self.extensions.is_empty() {
            return None;
        }
        // The dots of the name from the end: the extension after the last one, then after the one
        // before it, up to as many dots as the rules' extensions have.
        let mut dots = lower.rmatch_indices('.').map(|(index, _)| index);
        let mut candidates: [Option<usize>; 4] = [None; 4];
        for slot in candidates.iter_mut().take((self.extension_dots + 1).min(4)) {
            *slot = dots.next();
        }
        for index in candidates.iter().rev().flatten() {
            let extension = &lower[index + 1..];
            if extension.is_empty() {
                continue;
            }
            if let Some(entry) = self.extensions.get(extension) {
                return Some(entry);
            }
        }
        None
    }

    pub(in crate::base::model::icon_themes) fn is_empty(&self) -> bool {
        self.file_names.is_empty()
            && self.patterns.is_empty()
            && self.prefixes.is_empty()
            && self.extensions.is_empty()
    }
}
