use std::ops::Range;
use std::sync::Arc;

use flux_core::{ChangeSet, Rope};
use tree_sitter::{InputEdit, Tree};

use crate::HighlightSpan;
use crate::model::edit::input_edits;
use crate::model::highlight::{self, HighlightMaps};
use crate::model::injection::{Injector, edit_bytes, edit_layers, merge_ranges};
use crate::model::language::Language;
use crate::model::syntax::{
    InFlight, Injection, ParseJob, ParseResult, PendingEdit, Syntax, apply_edits,
};

/// More edited ranges than this are remembered as one, from the first to the last.
const MAX_EDITED: usize = 32;

impl Syntax {
    /// Empty state: no highlighting until the first parse.
    pub fn new(language: Arc<Language>) -> Self {
        Self {
            language,
            tree: None,
            layers: Vec::new(),
            edited: Vec::new(),
            reinject: true,
            newlines: None,
            dirty: true,
            version: 0,
            job: None,
            parser: None,
            layer_parser: None,
        }
    }

    /// The embedded documents of the latest parse, edited to match the current text, in order:
    /// a document's before the ones inside it.
    pub fn injections(&self) -> Vec<Injection> {
        self.layers
            .iter()
            .filter(|layer| layer.tree.is_some())
            .map(|layer| Injection {
                language: layer.language.clone(),
                depth: layer.depth,
                ranges: layer
                    .ranges()
                    .map(|range| range.start_byte..range.end_byte)
                    .collect(),
            })
            .collect()
    }

    /// The document's language and the languages embedded in it now, each once: the highlight
    /// maps a highlighting needs ([`HighlightMaps`]).
    pub fn languages(&self) -> Vec<Arc<Language>> {
        let mut languages = vec![self.language.clone()];
        for layer in &self.layers {
            if !languages
                .iter()
                .any(|known| Arc::ptr_eq(known, &layer.language))
            {
                languages.push(layer.language.clone());
            }
        }
        languages
    }

    /// The registered languages changed (a plugin installed, removed, turned on or off): the
    /// injections are looked up again — a language may have come or gone. Needs a parse.
    pub fn languages_changed(&mut self) {
        if !self.language.has_injections() && self.layers.is_empty() {
            return;
        }
        self.reinject = true;
        self.dirty = true;
    }

    pub fn language(&self) -> &Arc<Language> {
        &self.language
    }

    /// The current tree; after edits with no re-parse, it is the edited, stale one.
    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The deepest language and parse tree covering `byte`: an embedded injection layer when one
    /// covers `byte`, otherwise the document itself. Trees may be stale (shifted by edits since
    /// the last parse).
    pub fn tree_at(&self, byte: usize) -> (&Arc<Language>, Option<&Tree>) {
        for layer in self.layers.iter().rev() {
            if layer
                .ranges()
                .any(|range| range.start_byte <= byte && byte <= range.end_byte)
            {
                return (&layer.language, layer.tree.as_ref());
            }
        }
        (&self.language, self.tree.as_ref())
    }

    /// The nodes of the trees it keeps: the document's and its layers' (the memory report). Each
    /// tree knows its count: no walk.
    pub fn node_count(&self) -> usize {
        self.tree
            .iter()
            .chain(self.layers.iter().filter_map(|layer| layer.tree.as_ref()))
            .map(|tree| tree.root_node().descendant_count())
            .sum()
    }

    /// Whether a job is in progress (handed out and neither finished nor abandoned).
    pub fn is_parsing(&self) -> bool {
        self.job.as_ref().is_some_and(InFlight::is_alive)
    }

    /// Whether [`Syntax::parse_job`] would return a job right now.
    pub fn needs_parse(&self) -> bool {
        let pending = match &self.job {
            Some(job) if job.is_alive() => false,
            // An abandoned job: its snapshot was never parsed.
            Some(_) => true,
            None => self.dirty,
        };
        pending && !self.language.grammar_failed()
    }

    /// A document edit: `old_text` is the text before `changes`. Cheap: it only shifts the tree's
    /// nodes. If a parse is in progress, the edit is remembered so it can be replayed onto the
    /// parse result.
    pub fn edit(&mut self, old_text: &Rope, changes: &ChangeSet) {
        if changes.is_empty() {
            return;
        }
        if self.language.grammar_failed() {
            // A grammar that failed or got stuck is not parsed again: there is nothing to keep up
            // to date, and a stuck parse never hands its job back to replay the edits onto.
            self.tree = None;
            self.job = None;
            self.newlines = None;
            return;
        }
        if changes.len() != old_text.len_chars() {
            // The edit is not for this text: the tree can no longer be trusted.
            self.reset();
            return;
        }
        self.version += 1;
        self.dirty = true;
        self.forget_abandoned_job();
        if self.tree.is_none() && self.job.is_none() {
            // Nothing to edit: the next parse will start from scratch anyway.
            self.newlines = None;
            return;
        }
        match self.newlines {
            Some(newlines) => {
                let batch = input_edits(old_text, changes, newlines);
                if let Some(tree) = &mut self.tree {
                    apply_edits(tree, &batch.edits);
                }
                edit_layers(&mut self.layers, &batch.edits);
                self.record_edits(&batch.edits);
                self.newlines = Some(batch.newlines);
                if let Some(job) = &mut self.job {
                    job.pending.push(PendingEdit::Ready(batch.edits));
                }
            }
            None => {
                // The line count is unknown, so there is no tree and the first parse is in
                // progress.
                debug_assert!(self.tree.is_none());
                self.reinject = true;
                if let Some(job) = &mut self.job {
                    job.pending.push(PendingEdit::Deferred {
                        old_text: old_text.clone(),
                        changes: changes.clone(),
                    });
                }
            }
        }
    }

    /// A job to parse `text`, the document's current text. `None` if no parse is needed or one is
    /// already in progress (in that case, ask again after [`Syntax::finish`]).
    pub fn parse_job(&mut self, text: &Rope) -> Option<ParseJob> {
        if self.is_parsing() {
            return None;
        }
        self.forget_abandoned_job();
        if !self.dirty {
            return None;
        }
        if self.language.grammar_failed() {
            return None;
        }
        let token = Arc::new(());
        self.job = Some(InFlight {
            token: Arc::downgrade(&token),
            version: self.version,
            pending: Vec::new(),
        });
        self.dirty = false;
        let edited = std::mem::take(&mut self.edited);
        let edited = (!std::mem::take(&mut self.reinject)).then_some(edited);
        Some(ParseJob {
            language: self.language.clone(),
            text: text.clone(),
            old_tree: self.tree.clone(),
            parser: self.parser.take(),
            newlines: self.newlines,
            token,
            version: self.version,
            tree: None,
            injector: Box::new(Injector::new(
                self.layers.clone(),
                edited,
                self.layer_parser.take(),
            )),
        })
    }

    /// Installs the result of a job issued by this `Syntax`, replaying the edits made after the job
    /// started; if there were any, the state stays "needs parse". A foreign or stale result (after
    /// [`Syntax::reset`]) is discarded: returns `false`.
    pub fn finish(&mut self, result: ParseResult) -> bool {
        let ParseResult {
            tree,
            layers,
            parser,
            layer_parser,
            newlines,
            token,
            version,
        } = result;
        let Some(job) = self
            .job
            .take_if(|job| std::ptr::eq(job.token.as_ptr(), Arc::as_ptr(&token)))
        else {
            return false;
        };
        debug_assert_eq!(job.version, version);
        debug_assert_eq!(job.version + job.pending.len() as u64, self.version);
        if let Some(parser) = parser {
            self.parser.get_or_insert(parser);
        }
        if let Some(parser) = layer_parser {
            self.layer_parser.get_or_insert(parser);
        }
        let Some(mut tree) = tree else {
            // The parse failed: the previous (edited) tree and layers stay, and the edits it took
            // are looked at again.
            self.reinject = true;
            return true;
        };
        let mut layers = layers;
        let mut newlines = newlines;
        for pending in job.pending {
            match pending {
                PendingEdit::Ready(edits) => {
                    apply_edits(&mut tree, &edits);
                    edit_layers(&mut layers, &edits);
                }
                PendingEdit::Deferred { old_text, changes } => {
                    let batch = input_edits(&old_text, &changes, newlines);
                    apply_edits(&mut tree, &batch.edits);
                    edit_layers(&mut layers, &batch.edits);
                    newlines = batch.newlines;
                }
            }
        }
        self.tree = Some(tree);
        self.layers = layers;
        self.newlines.get_or_insert(newlines);
        true
    }

    /// Forgets the tree: the next parse starts from scratch, and there is no highlighting until
    /// then. For edits that can't be expressed through a [`ChangeSet`] (the file was re-read from
    /// disk). The result of an already issued job will be discarded.
    pub fn reset(&mut self) {
        self.tree = None;
        self.layers.clear();
        self.edited.clear();
        self.reinject = true;
        self.newlines = None;
        self.job = None;
        self.dirty = true;
        self.version += 1;
    }

    /// Lets the trees and the parsers go: a tab long out of sight (release 0.9.0). Like
    /// [`Syntax::reset`], the next parse starts from scratch, and there is no highlighting until
    /// then.
    pub fn release(&mut self) {
        self.reset();
        self.parser = None;
        self.layer_parser = None;
    }

    /// Highlighting for the lines `lines` (ropey lines): a vector of spans for each existing line
    /// in the range. Columns are in characters within the line, excluding the newline. Before the
    /// first parse, the vectors are empty. `maps` has the document language's map — a
    /// [`HighlightMap`](crate::HighlightMap) — and those of the embedded languages; an embedded
    /// document without one keeps the host's highlighting.
    pub fn highlight_lines(
        &self,
        text: &Rope,
        lines: Range<usize>,
        maps: &(impl HighlightMaps + ?Sized),
    ) -> Vec<Vec<HighlightSpan>> {
        highlight::highlight_lines(
            self.tree.as_ref(),
            &self.language,
            &self.layers,
            text,
            lines,
            maps,
        )
    }

    /// Remembers where the edits of one change put new text, in the current text's coordinates:
    /// the next job looks for injections there.
    fn record_edits(&mut self, edits: &[InputEdit]) {
        if !self.language.has_injections() {
            return;
        }
        for edit in edits.iter().rev() {
            for range in &mut self.edited {
                *range = edit_bytes(range, edit);
            }
        }
        // The edits are in the old text's coordinates: each moves by those before it.
        let mut shift = 0isize;
        for edit in edits {
            let start = edit.start_byte.saturating_add_signed(shift);
            let end = edit.new_end_byte.saturating_add_signed(shift);
            self.edited.push(start..end);
            shift += edit.new_end_byte as isize - edit.old_end_byte as isize;
        }
        let mut edited = merge_ranges(std::mem::take(&mut self.edited));
        if edited.len() > MAX_EDITED {
            edited = std::iter::once(edited[0].start..edited[edited.len() - 1].end).collect();
        }
        self.edited = edited;
    }

    /// The job was abandoned before reaching `finish`: its snapshot was never parsed.
    fn forget_abandoned_job(&mut self) {
        if self.job.take_if(|job| !job.is_alive()).is_some() {
            self.dirty = true;
            // The edits it took are gone with it.
            self.reinject = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::language::language_by_name;

    #[test]
    fn the_tree_knows_its_nodes() {
        crate::standard::register();
        let text = Rope::from_str("fn main() { let x = 1; }\n");
        let mut syntax = Syntax::new(language_by_name("rust").unwrap());
        assert_eq!(syntax.node_count(), 0);
        let job = syntax.parse_job(&text).unwrap();
        assert!(syntax.finish(job.run()));
        assert!(syntax.node_count() > 10, "{}", syntax.node_count());
    }

    #[test]
    fn no_job_when_nothing_changed() {
        let text = Rope::from_str("a = 1\n");
        crate::standard::register();
        let mut syntax = Syntax::new(language_by_name("python").unwrap());
        assert!(syntax.needs_parse());
        let job = syntax.parse_job(&text).unwrap();
        assert!(syntax.is_parsing());
        assert!(syntax.parse_job(&text).is_none(), "one job at a time");
        assert!(syntax.finish(job.run()));
        assert!(!syntax.needs_parse());
        assert!(syntax.parse_job(&text).is_none());

        let mut new_text = text.clone();
        let empty = ChangeSet::identity(text.len_chars());
        syntax.edit(&text, &empty);
        assert!(!syntax.needs_parse(), "identity change is not an edit");
        let cs = ChangeSet::from_changes(text.len_chars(), [(0, 1, Some("b".into()))]);
        syntax.edit(&text, &cs);
        cs.apply(&mut new_text);
        assert!(syntax.needs_parse());
        assert!(syntax.parse_job(&new_text).is_some());
    }

    #[test]
    fn parser_is_reused_between_jobs() {
        let text = Rope::from_str("x\n");
        crate::standard::register();
        let mut syntax = Syntax::new(language_by_name("rust").unwrap());
        let job = syntax.parse_job(&text).unwrap();
        assert!(job.parser.is_none());
        syntax.finish(job.run());
        syntax.reset();
        let job = syntax.parse_job(&text).unwrap();
        assert!(job.parser.is_some());
    }
}
