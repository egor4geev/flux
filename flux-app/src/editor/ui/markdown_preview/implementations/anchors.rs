//! The headings' anchors, as GitHub makes them.

use std::collections::HashMap;

use crate::editor::ui::markdown_preview::{Doc, DocBlock, Kind};

/// Anchors for the headings, as GitHub makes them: lowercase, punctuation dropped, spaces as
/// hyphens; a repeated one gets `-1`, `-2`.
pub(in crate::editor::ui::markdown_preview) fn assign_anchors(blocks: &mut [DocBlock]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for block in blocks {
        if let Kind::Heading { spans, anchor, .. } = &mut block.kind {
            let text: String = spans.iter().map(|span| span.text.as_str()).collect();
            let base = slug(&text);
            let count = seen.entry(base.clone()).or_insert(0);
            *anchor = if *count == 0 {
                base
            } else {
                format!("{base}-{count}")
            };
            *count += 1;
        }
    }
}

/// A heading's text as GitHub's anchor.
pub fn slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// The anchors of a document's headings: anchor → block.
pub(in crate::editor::ui::markdown_preview) fn anchors(doc: &Doc) -> HashMap<String, usize> {
    doc.blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| match &block.kind {
            Kind::Heading { anchor, .. } => Some((anchor.clone(), index)),
            _ => None,
        })
        .collect()
}
