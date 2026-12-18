use flux_plugin::api::ui::{Element, ElementKind};

/// Elements nested deeper are not drawn: a broken view can't take the window down.
pub(in crate::plugins::ui::view) const MAX_DEPTH: usize = 32;

/// Which elements have a tree inside them (by index), following children as drawn: each element
/// once, no deeper than [`MAX_DEPTH`].
pub(in crate::plugins::ui::view) fn holds_tree(elements: &[Element]) -> Vec<bool> {
    // A conversation and a gallery take the remaining height as a tree does.
    holds(elements, |kind| {
        matches!(
            kind,
            ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_)
        )
    })
}

/// Which elements have a tree of cards inside them.
pub(in crate::plugins::ui::view) fn holds_cards(elements: &[Element]) -> Vec<bool> {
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
