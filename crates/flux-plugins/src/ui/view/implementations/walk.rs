use std::collections::HashSet;

use flux_plugin::api::ui::Element;

use crate::model::view::MAX_DEPTH;
use crate::ui::view::Walk;

impl<'a> Walk<'a> {
    pub(in crate::ui::view) fn new(elements: &'a [Element]) -> Self {
        Self {
            elements,
            drawn: HashSet::new(),
            depth: 0,
        }
    }

    /// The element to draw, its children next; none — it isn't there, was drawn already or is too
    /// deep. [`Self::leave`] after its children.
    pub(in crate::ui::view) fn enter(&mut self, index: usize) -> Option<&'a Element> {
        let element = self.elements.get(index)?;
        if self.depth > MAX_DEPTH || !self.drawn.insert(index) {
            return None;
        }
        self.depth += 1;
        Some(element)
    }

    pub(in crate::ui::view) fn leave(&mut self) {
        self.depth -= 1;
    }
}

#[cfg(test)]
mod tests {
    use flux_plugin::api::ui::ElementKind;

    use super::*;

    fn column(children: &[u32]) -> Element {
        Element {
            id: String::new(),
            kind: ElementKind::Column,
            children: children.to_vec(),
        }
    }

    fn visit(walk: &mut Walk, index: usize) -> usize {
        let Some(element) = walk.enter(index) else {
            return 0;
        };
        let below: usize = element
            .children
            .iter()
            .map(|&child| visit(walk, child as usize))
            .sum();
        walk.leave();
        1 + below
    }

    #[test]
    fn a_cycle_and_a_missing_child_are_drawn_once_or_not_at_all() {
        let elements = [column(&[1, 1, 7]), column(&[0])];
        assert_eq!(visit(&mut Walk::new(&elements), 0), 2);
    }

    #[test]
    fn a_deep_view_is_cut() {
        let elements: Vec<Element> = (0..100).map(|at| column(&[at + 1])).collect();
        assert_eq!(visit(&mut Walk::new(&elements), 0), MAX_DEPTH + 1);
    }
}
