use std::cell::Cell;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use flux_core::{Rope, TextChange};
use flux_syntax::{HighlightMap, HighlightSpan, Language, Syntax, language_for_path};

use crate::model::highlighter::{Highlighter, MAX_HIGHLIGHT_BYTES};
use flux_base::i18n::{tr, trf};
use flux_base::theme::Theme;

impl Highlighter {
    /// The language is determined by the path; an unnamed document and files larger than
    /// [`MAX_HIGHLIGHT_BYTES`] have no highlighting.
    pub fn new(path: Option<&Path>, text: &Rope) -> Self {
        let generation = flux_syntax::generation();
        let language = path.and_then(language_for_path);
        let syntax = language
            .clone()
            .filter(|_| text.len_bytes() <= MAX_HIGHLIGHT_BYTES)
            .map(Syntax::new);
        Self {
            language,
            generation,
            syntax,
            maps: Vec::new(),
            parse_task: None,
            wanted: false,
            last_drawn: None,
            last_lines: Cell::new((0, 0)),
            kept: None,
        }
    }

    /// The document's syntax trees (the root tree and any embedded injection layers).
    pub fn syntax(&self) -> Option<&Syntax> {
        self.syntax.as_ref()
    }

    /// The language of the tree and its nodes (the memory report); `None` without a syntax.
    pub fn tree_facts(&self) -> Option<(String, usize)> {
        let syntax = self.syntax.as_ref()?;
        Some((syntax.language().name().to_string(), syntax.node_count()))
    }

    /// The label for the status bar.
    pub fn status(&self) -> String {
        match (&self.language, &self.syntax) {
            (None, _) => tr("Plain Text").into(),
            // A grammar that couldn't be loaded or got stuck: the plugin's log says why.
            (Some(language), Some(_)) if language.grammar_failed() => {
                trf("{0} (no highlighting)", &[&language.display_name()])
            }
            (Some(language), Some(_)) => language.display_name().into(),
            (Some(language), None) => trf("{0} (no highlighting)", &[&language.display_name()]),
        }
    }

    /// A change to the document text: cheap, it only shifts tree nodes.
    pub fn edit(&mut self, change: &TextChange) {
        self.kept = None;
        if let Some(syntax) = &mut self.syntax {
            syntax.edit(&change.old_text, &change.changes);
        }
    }

    /// The document got a path ("Save As"). If the language changed, the syntax is set up anew;
    /// `true` means a parse is needed.
    pub fn set_path(&mut self, path: &Path, text: &Rope) -> bool {
        if language_for_path(path) == self.language {
            return false;
        }
        *self = Self::new(Some(path), text);
        self.syntax.is_some()
    }

    /// The document's language as registered now (plugins turned on or off, installed, removed).
    /// If it changed, the syntax is set up anew; `true` means a parse is needed.
    pub fn languages_changed(&mut self, path: Option<&Path>, text: &Rope) -> bool {
        let generation = flux_syntax::generation();
        if generation == self.generation {
            return false;
        }
        self.generation = generation;
        if path.and_then(language_for_path) == self.language {
            // The same language, but one it embeds may have come or gone.
            let Some(syntax) = &mut self.syntax else {
                return false;
            };
            syntax.languages_changed();
            self.maps
                .retain(|map| flux_syntax::languages().contains(map.language()));
            return syntax.needs_parse();
        }
        *self = Self::new(path, text);
        self.syntax.is_some()
    }

    /// Spans of the visible lines; empty until there is a tree or a mapping to the theme. While a
    /// tree that went is parsed again, the colors kept from it.
    pub fn highlight_lines(&self, text: &Rope, lines: Range<usize>) -> Vec<Vec<HighlightSpan>> {
        self.last_lines.set((lines.start, lines.end));
        match &self.syntax {
            Some(syntax) if syntax.tree().is_none() => self.kept_lines(lines),
            Some(syntax) if !self.maps.is_empty() => {
                syntax.highlight_lines(text, lines, &self.maps)
            }
            _ => Vec::new(),
        }
    }

    /// The kept colors of `lines`; none for lines out of the kept piece.
    fn kept_lines(&self, lines: Range<usize>) -> Vec<Vec<HighlightSpan>> {
        let Some(kept) = &self.kept else {
            return Vec::new();
        };
        lines
            .map(|line| {
                line.checked_sub(kept.first)
                    .and_then(|index| kept.spans.get(index))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Rebuilds the mapping of captures to theme scopes (the theme changed). Until a language's
    /// query is compiled in the background, it has no mapping.
    pub fn refresh_map(&mut self, theme: &Theme) {
        self.kept = None;
        self.maps.clear();
        self.ensure_map(theme);
    }

    /// Adds the mappings of the languages that have none yet: the document's and the embedded
    /// ones whose queries are compiled.
    pub(in crate::model::highlighter) fn ensure_map(&mut self, theme: &Theme) {
        let Some(syntax) = &self.syntax else {
            return;
        };
        let missing: Vec<Arc<Language>> = syntax
            .languages()
            .into_iter()
            .filter(|language| !self.maps.iter().any(|map| map.language() == language))
            .collect();
        if missing.is_empty() {
            return;
        }
        let scopes = theme.syntax_scopes();
        for language in missing {
            if let Some(map) = HighlightMap::try_new(&language, &scopes) {
                self.maps.push(map);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_spans_before_the_first_parse() {
        flux_syntax::standard::register();
        let text = Rope::from_str("fn main() {}\n");
        let h = Highlighter::new(Some(Path::new("/a/main.rs")), &text);
        assert!(h.highlight_lines(&text, 0..2).is_empty());
    }
}
