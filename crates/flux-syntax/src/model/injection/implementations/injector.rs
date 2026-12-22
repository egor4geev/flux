use std::collections::VecDeque;
use std::ops::{ControlFlow, Range};
use std::sync::Arc;
use std::time::Instant;

use flux_core::Rope;
use tree_sitter::{ParseOptions, ParseState, Point, Tree};

use crate::model::injection::{
    Found, HostRef, Injector, Interrupted, Layer, NewState, Part, find, merge_ranges,
};
use crate::model::language::Language;
use crate::model::text::chunk_from;
use crate::services::stores::GrammarParser;

/// How deep injections nest: a document's own are depth 1, those inside them 2, and so on.
pub(crate) const MAX_DEPTH: usize = 4;

/// At most this many layers in a document: a guard against pathological files.
const MAX_LAYERS: usize = 4096;

impl Injector {
    pub(crate) fn new(
        old: Vec<Layer>,
        edited: Option<Vec<Range<usize>>>,
        parser: Option<GrammarParser>,
    ) -> Self {
        Self {
            old,
            edited,
            new: Vec::new(),
            state: Vec::new(),
            queue: VecDeque::new(),
            started: false,
            parser,
        }
    }

    /// Whether the job may parse a WebAssembly grammar: an old or a found layer's.
    pub(crate) fn has_wasm(&self) -> bool {
        self.old
            .iter()
            .chain(&self.new)
            .any(|layer| layer.language.is_wasm())
    }

    /// The new layers and the parser, once [`Injector::run`] has finished.
    pub(crate) fn into_parts(self) -> (Vec<Layer>, Option<GrammarParser>) {
        (self.new, self.parser)
    }

    /// Finds and parses the layers of the document whose new tree is `tree` (`old_tree` — its
    /// edited old one). With a `deadline` (on the UI thread) it stops at a layer of a WebAssembly
    /// grammar, at a language not loaded yet and at the deadline.
    pub(crate) fn run(
        &mut self,
        text: &Rope,
        language: &Arc<Language>,
        tree: &Tree,
        old_tree: Option<&Tree>,
        deadline: Option<Instant>,
    ) -> ControlFlow<Interrupted> {
        if !self.started {
            self.started = true;
            if language.has_injections() {
                self.inject(text, HostRef::Document, language, tree, old_tree);
            }
        }
        while let Some(&index) = self.queue.front() {
            if self.state[index].parse {
                let language = &self.new[index].language;
                if deadline.is_some() && (language.is_wasm() || !language.is_ready()) {
                    return ControlFlow::Break(Interrupted);
                }
                self.parse(text, index, deadline)?;
            }
            self.queue.pop_front();
            let layer = &self.new[index];
            if let Some(tree) = layer.tree.clone() {
                let language = layer.language.clone();
                let old_tree = self.state[index]
                    .origin
                    .and_then(|origin| self.old[origin].tree.clone());
                self.inject(
                    text,
                    HostRef::Layer(index),
                    &language,
                    &tree,
                    old_tree.as_ref(),
                );
            }
        }
        ControlFlow::Continue(())
    }

    /// Parses the new layer `index`, from its old tree when it continues one.
    fn parse(
        &mut self,
        text: &Rope,
        index: usize,
        deadline: Option<Instant>,
    ) -> ControlFlow<Interrupted> {
        let language = self.new[index].language.clone();
        let ranges = self.new[index].included_ranges();
        let old_tree = self.state[index]
            .origin
            .and_then(|origin| self.old[origin].tree.as_ref());
        // A WebAssembly grammar parses with a parser of its language's pool: its store has loaded
        // only that grammar, and other tabs parse in it too. The grammars built into Flux share
        // the layers' parser.
        let mut pooled = None;
        let parser = if language.is_wasm() {
            pooled = language.stores().take(&language);
            pooled.as_mut()
        } else {
            Some(self.parser.get_or_insert_with(GrammarParser::default))
        };
        let mut tree = None;
        let mut timed_out = false;
        if let Some(parser) = parser
            && !ranges.is_empty()
            && language
                .grammar()
                .is_some_and(|grammar| parser.set_language(grammar).is_ok())
            && parser.set_included_ranges(&ranges).is_ok()
        {
            // Compiled here, off the UI thread, for the highlighting and the layers inside.
            language.query();
            language.injections();
            let _watch = language
                .is_wasm()
                .then(|| crate::services::wasm::Watch::start(&language));
            let mut read = |byte: usize, _: Point| chunk_from(text, byte);
            tree = match deadline {
                None => parser.parse_with_options(&mut read, old_tree, None),
                Some(deadline) => {
                    let mut progress = |_: &ParseState| {
                        if Instant::now() >= deadline {
                            timed_out = true;
                            ControlFlow::Break(())
                        } else {
                            ControlFlow::Continue(())
                        }
                    };
                    let options = ParseOptions::new().progress_callback(&mut progress);
                    parser.parse_with_options(&mut read, old_tree, Some(options))
                }
            };
            if timed_out {
                // The next run parses it again from the start.
                parser.reset();
            }
        }
        if let Some(parser) = pooled {
            language.stores().give_back(parser);
        }
        if timed_out {
            return ControlFlow::Break(Interrupted);
        }
        let layer = &mut self.new[index];
        layer.tree = tree;
        layer.dirty = false;
        self.state[index].parse = false;
        self.state[index].parsed = true;
        ControlFlow::Continue(())
    }

    /// Finds the layers embedded in a host — the document or a new layer — and queues them.
    fn inject(
        &mut self,
        text: &Rope,
        host: HostRef,
        language: &Arc<Language>,
        tree: &Tree,
        old_tree: Option<&Tree>,
    ) {
        let (parent, depth, host_ranges, origin, reparsed) = match host {
            HostRef::Document => (None, 1, None, Some(None), true),
            HostRef::Layer(index) => {
                let layer = &self.new[index];
                let state = &self.state[index];
                (
                    Some(index),
                    layer.depth + 1,
                    Some(layer.included_ranges()),
                    state.origin.map(Some),
                    state.parsed,
                )
            }
        };
        // The host's old layers: those of the document, or of the old layer it continues.
        let old_children: Vec<usize> = match origin {
            Some(old_parent) => (0..self.old.len())
                .filter(|&old| self.old[old].parent == old_parent)
                .collect(),
            None => Vec::new(),
        };
        if depth > crate::model::injection::MAX_DEPTH || self.new.len() >= MAX_LAYERS {
            return;
        }
        // The layers found, with the old ones they continue and whether they are to be parsed:
        // queued in the order of their text.
        let mut children: Vec<(Layer, Option<usize>, bool)> = Vec::new();
        if !reparsed && self.edited.is_some() {
            // The host is as it was: so are the layers in it.
            for old in old_children {
                children.push((self.old[old].clone(), Some(old), false));
            }
            self.push_all(children, parent);
            return;
        }
        let Some(query) = language.injections() else {
            return;
        };
        let regions = match (&self.edited, old_tree) {
            (Some(edited), Some(old_tree)) => Some(merge_ranges(
                old_tree
                    .changed_ranges(tree)
                    .map(|range| range.start_byte..range.end_byte)
                    .chain(edited.iter().cloned())
                    .collect(),
            )),
            _ => None,
        };
        let touched = |extent: &Range<usize>| {
            regions.as_ref().is_none_or(|regions| {
                regions
                    .iter()
                    .any(|region| region.start <= extent.end && extent.start <= region.end)
            })
        };
        let found = find(
            query,
            tree,
            text,
            host_ranges.as_deref(),
            regions.as_deref(),
        );
        let overlaps_found = |layer: &Layer| {
            let span = layer.span();
            found.iter().any(|found| {
                found
                    .part
                    .ranges
                    .iter()
                    .any(|range| range.start_byte < span.end && span.start < range.end_byte)
            })
        };

        // The old layers the changes don't reach stay as they are; the others may lend their trees
        // to the layers found again.
        let mut lenders = Vec::new();
        let mut combined_old: Vec<(usize, Vec<Part>)> = Vec::new();
        for &old in &old_children {
            let layer = &self.old[old];
            if layer.combined.is_some() {
                let kept = layer
                    .parts
                    .iter()
                    .filter(|part| !touched(&part.extent))
                    .cloned()
                    .collect();
                combined_old.push((old, kept));
            } else if layer.parts.iter().any(|part| touched(&part.extent)) || overlaps_found(layer)
            {
                lenders.push(old);
            } else {
                children.push((layer.clone(), Some(old), false));
            }
        }

        let mut combined_new: Vec<(Arc<Language>, usize, Vec<Part>)> = Vec::new();
        for found in found {
            let Found {
                language,
                combined,
                part,
            } = found;
            if let Some(pattern) = combined {
                match combined_new.iter_mut().find(|(known, known_pattern, _)| {
                    Arc::ptr_eq(known, &language) && *known_pattern == pattern
                }) {
                    Some((_, _, parts)) => parts.push(part),
                    None => combined_new.push((language, pattern, vec![part])),
                }
                continue;
            }
            let same = |old: &usize| Arc::ptr_eq(&self.old[*old].language, &language);
            // The same text untouched: the old tree as it is; otherwise the old tree of the same
            // language over the same text, to reparse from.
            let unchanged = lenders.iter().position(|old| {
                let layer = &self.old[*old];
                same(old)
                    && !layer.dirty
                    && layer.tree.is_some()
                    && layer.parts.len() == 1
                    && layer.parts[0].ranges == part.ranges
            });
            let layer = Layer {
                language: language.clone(),
                depth,
                parent,
                parts: vec![part],
                combined: None,
                tree: None,
                dirty: false,
            };
            if let Some(position) = unchanged {
                let old = lenders.remove(position);
                let mut layer = layer;
                layer.tree = self.old[old].tree.clone();
                children.push((layer, Some(old), false));
                continue;
            }
            let span = layer.span();
            let lender = lenders.iter().position(|old| {
                let old_span = self.old[*old].span();
                same(old) && old_span.start < span.end && span.start < old_span.end
            });
            let origin = lender.map(|position| lenders.remove(position));
            children.push((layer, origin, true));
        }

        // Combined: the old layer's parts the changes don't reach, with the ones found again.
        for (old, kept) in &combined_old {
            let layer = &self.old[*old];
            let pattern = layer.combined.unwrap_or_default();
            let position = combined_new.iter().position(|(language, known, _)| {
                Arc::ptr_eq(language, &layer.language) && *known == pattern
            });
            let mut parts = kept.clone();
            if let Some(position) = position {
                parts.extend(combined_new.remove(position).2);
            }
            parts.sort_by_key(|part| part.extent.start);
            parts.dedup_by(|a, b| a.ranges == b.ranges);
            if parts.is_empty() {
                continue;
            }
            let unchanged = !layer.dirty && layer.tree.is_some() && parts == layer.parts;
            let new = Layer {
                parts,
                tree: unchanged.then(|| layer.tree.clone()).flatten(),
                dirty: false,
                parent,
                depth,
                ..layer.clone()
            };
            children.push((new, Some(*old), !unchanged));
        }
        for (language, pattern, mut parts) in combined_new {
            parts.sort_by_key(|part| part.extent.start);
            parts.dedup_by(|a, b| a.ranges == b.ranges);
            let layer = Layer {
                language,
                depth,
                parent,
                parts,
                combined: Some(pattern),
                tree: None,
                dirty: false,
            };
            children.push((layer, None, true));
        }
        self.push_all(children, parent);
    }

    /// Adds the layers of a host and queues them, in the order of their text.
    fn push_all(&mut self, mut children: Vec<(Layer, Option<usize>, bool)>, parent: Option<usize>) {
        children.sort_by_key(|(layer, ..)| (layer.span().start, layer.span().end));
        for (mut layer, origin, parse) in children {
            if self.new.len() >= MAX_LAYERS {
                return;
            }
            layer.parent = parent;
            let parse = parse || layer.tree.is_none();
            self.new.push(layer);
            self.state.push(NewState {
                origin,
                parse,
                parsed: false,
            });
            self.queue.push_back(self.new.len() - 1);
        }
    }
}
