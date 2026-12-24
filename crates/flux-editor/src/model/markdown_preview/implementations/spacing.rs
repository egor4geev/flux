//! The sizes of headings and the space between blocks.

use crate::model::markdown_preview::{DocBlock, Kind};

/// The size of a heading's text and its line.
pub fn heading_size(level: u8) -> (f32, f32) {
    match level {
        1 => (24., 31.),
        2 => (18., 23.5),
        3 => (15., 20.),
        4 => (14., 19.),
        _ => (13., 18.),
    }
}

/// The space above and under a block, the margins of neighbors taken together as on a web page: a block adds above
/// itself only what the one before it lacks. None at the ends of `blocks`.
pub fn spacing(blocks: &[DocBlock], index: usize) -> (f32, f32) {
    let above = |kind: &Kind| match kind {
        Kind::Heading { level, .. } => heading_size(*level).0 * 1.5,
        Kind::Rule => 18.,
        _ => 0.,
    };
    let under = |kind: &Kind, next: &Kind| match (kind, next) {
        (Kind::Item { .. }, Kind::Item { .. }) => 3.,
        (Kind::Heading { level, .. }, _) => heading_size(*level).0 * 0.55,
        (Kind::Rule, _) => 18.,
        _ => 14.,
    };
    let kind = &blocks[index].kind;
    let top = index.checked_sub(1).map_or(0., |before| {
        (above(kind) - under(&blocks[before].kind, kind)).max(0.)
    });
    let bottom = blocks
        .get(index + 1)
        .map_or(0., |next| under(kind, &next.kind));
    (top.round(), bottom.round())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::markdown_preview::parse_document;

    #[test]
    fn margins_of_neighbors_are_taken_together() {
        let doc = parse_document("# A\n\ntext\n\n## B\n\n- one\n- two\n\ntext\n");
        let gaps: Vec<_> = (0..doc.blocks.len())
            .map(|index| spacing(&doc.blocks, index))
            .collect();
        assert_eq!(
            gaps,
            [
                // The page's own edges are not the blocks' business.
                (0., 13.),
                (0., 14.),
                // 27 above a second heading: 14 of them are the paragraph's.
                (13., 10.),
                (0., 3.),
                (0., 14.),
                (0., 0.),
            ]
        );
    }
}
