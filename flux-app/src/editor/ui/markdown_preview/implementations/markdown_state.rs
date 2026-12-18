use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use gpui::{ListAlignment, ListState, px};

use crate::base::settings::MarkdownLayout;
use crate::editor::ui::markdown_preview::{
    COLUMN_MAX_WIDTH, Doc, DocBlock, INSET_X, MarkdownState, measure_images, parse_document,
};

impl MarkdownState {
    pub(in crate::editor::ui::markdown_preview) fn new(
        text: &str,
        dir: Option<&Path>,
        layout: MarkdownLayout,
    ) -> Self {
        let mut doc = parse_document(text);
        measure_images(&mut doc, dir);
        let list = ListState::new(doc.blocks.len(), ListAlignment::Top, px(600.));
        Self {
            layout,
            doc: Rc::new(doc),
            list,
            width: Rc::new(Cell::new(COLUMN_MAX_WIDTH + 2. * INSET_X)),
            synced: Rc::new(Cell::new(None)),
            parse: None,
            stale: false,
            glide: None,
            switched: None,
            pictures: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    /// Takes a newly parsed document: only the blocks that differ are measured again.
    pub(in crate::editor::ui::markdown_preview) fn replace(&mut self, doc: Doc) {
        let old = &self.doc.blocks;
        let new = &doc.blocks;
        let same = |a: &DocBlock, b: &DocBlock| a.kind == b.kind && a.centered == b.centered;
        let prefix = old
            .iter()
            .zip(new)
            .take_while(|(a, b)| same(a, b) && a.lines == b.lines)
            .count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(a, b)| same(a, b))
            .count();
        let old_range = prefix..old.len() - suffix;
        let count = new.len() - suffix - prefix;
        if old_range.is_empty() && count == 0 && old.len() == new.len() {
            // Only the lines moved (an edit inside a block's lines did nothing to its look).
            self.doc = Rc::new(doc);
            return;
        }
        self.list.splice(old_range, count);
        self.doc = Rc::new(doc);
        self.synced.set(None);
    }
}
