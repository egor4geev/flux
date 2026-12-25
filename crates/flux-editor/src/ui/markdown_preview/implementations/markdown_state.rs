use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use gpui::{ListAlignment, ListState, px};

use crate::model::markdown_preview::{Doc, DocBlock, parse_document};
use crate::services::markdown_preview::measure_images;
use crate::ui::markdown_preview::{COLUMN_MAX_WIDTH, INSET_X, MarkdownState};
use flux_base::settings::MarkdownLayout;

impl MarkdownState {
    pub(in crate::ui::markdown_preview) fn new(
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
            tables: Rc::default(),
            segments: Rc::default(),
        }
    }

    /// Takes a newly parsed document: only the blocks that differ are measured again.
    pub(in crate::ui::markdown_preview) fn replace(&mut self, doc: Doc) {
        self.tables.borrow_mut().clear();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_splices_only_the_changed_blocks() {
        let mut state =
            MarkdownState::new("# A\n\none\n\ntwo\n\nthree\n", None, MarkdownLayout::Split);
        assert_eq!(state.list.item_count(), 4);
        state.replace(parse_document(
            "# A\n\none\n\ntwo, longer\nand more\n\nthree\n",
        ));
        assert_eq!(state.list.item_count(), 4);
        assert_eq!(state.doc.blocks[3].lines, 7..8);
        state.replace(parse_document("# A\n\none\n"));
        assert_eq!(state.list.item_count(), 2);
    }
}
