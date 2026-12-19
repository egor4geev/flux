use std::collections::HashMap;
use std::time::Instant;

use flux_plugin::api::ui::{Element, ElementKind, TreeSpec};

use crate::plugins::model::view::{TreeState, came_in};

/// Elements nested deeper are not drawn: a broken view can't take the window down.
pub(in crate::plugins) const MAX_DEPTH: usize = 32;

/// Which elements have a tree inside them (by index), following children as drawn: each element
/// once, no deeper than [`MAX_DEPTH`].
pub(in crate::plugins) fn holds_tree(elements: &[Element]) -> Vec<bool> {
    // A conversation and a gallery take the remaining height as a tree does.
    holds(elements, |kind| {
        matches!(
            kind,
            ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_)
        )
    })
}

/// Which elements have a tree of cards inside them.
pub(in crate::plugins) fn holds_cards(elements: &[Element]) -> Vec<bool> {
    holds(
        elements,
        |kind| matches!(kind, ElementKind::Tree(spec) if spec.cards),
    )
}

/// Which elements have an element of the kind `is` inside them (or are one).
fn holds(elements: &[Element], is: impl Fn(&ElementKind) -> bool) -> Vec<bool> {
    fn visit(
        elements: &[Element],
        index: usize,
        depth: usize,
        is: &dyn Fn(&ElementKind) -> bool,
        out: &mut Vec<Option<bool>>,
    ) -> bool {
        let Some(element) = elements.get(index) else {
            return false;
        };
        if let Some(known) = out[index] {
            return known;
        }
        if depth > MAX_DEPTH {
            return false;
        }
        // A cycle back here: not a tree on that path.
        out[index] = Some(false);
        let mut holds = is(&element.kind);
        for &child in &element.children {
            holds |= visit(elements, child as usize, depth + 1, is, out);
        }
        out[index] = Some(holds);
        holds
    }
    let mut out = vec![None; elements.len()];
    if !elements.is_empty() {
        visit(elements, 0, 0, &is, &mut out);
    }
    out.into_iter()
        .map(|known| known.unwrap_or(false))
        .collect()
}

/// Applies a tree on the UI thread, recording arrivals before the next tree is processed.
pub(in crate::plugins) fn sync_tree(
    trees: &mut HashMap<String, TreeState>,
    id: &str,
    spec: &mut TreeSpec,
    arrivals: bool,
    columns: &HashMap<String, usize>,
    column: usize,
    now: Instant,
) {
    // The rows move into the tree's state: the stored view stays light.
    let spec = std::mem::replace(
        spec,
        TreeSpec {
            rows: Vec::new(),
            empty_text: spec.empty_text.clone(),
            cards: spec.cards,
            two_line: spec.two_line,
        },
    );
    let filled = trees.contains_key(id);
    let tree = trees.entry(id.to_owned()).or_insert_with(TreeState::new);
    let came = if arrivals && filled {
        let moves = spec.cards.then_some((columns, column));
        came_in(&tree.rows, &spec.rows, moves)
    } else {
        Vec::new()
    };
    tree.update(spec);
    tree.arrive(came, now);
    tree.column = column;
}

/// Each card's column (its tree's place among the view's trees), as the last view had it. Runs on the UI thread.
pub(in crate::plugins) fn card_columns(
    trees: &HashMap<String, TreeState>,
) -> HashMap<String, usize> {
    trees
        .values()
        .filter(|tree| tree.cards)
        .flat_map(|tree| tree.rows.iter().map(|row| (row.key.clone(), tree.column)))
        .collect()
}
