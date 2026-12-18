//! The pane tree of a terminal tab: splits along an axis, each child with its share of the space.

use gpui::Axis;

/// A node of the pane tree: a terminal (generic only for the tests), or a split.
pub(crate) enum Pane<T> {
    Leaf(T),
    Split(Split<T>),
}

/// Panes along one axis: side by side (`Horizontal`) or one above another (`Vertical`).
pub(crate) struct Split<T> {
    pub(crate) axis: Axis,
    pub(crate) children: Vec<Pane<T>>,
    /// Each child's share of the split's length; they add up to 1.
    pub(crate) ratios: Vec<f32>,
}

impl<T: Clone + PartialEq> Pane<T> {
    /// The terminals in order: left to right, top to bottom.
    pub(crate) fn leaves(&self, out: &mut Vec<T>) {
        match self {
            Pane::Leaf(leaf) => out.push(leaf.clone()),
            Pane::Split(split) => split.children.iter().for_each(|child| child.leaves(out)),
        }
    }

    /// Puts `new` next to `target` along `axis`: into the split `target` already sits in when it
    /// runs the same way (taking half of `target`'s share), otherwise into a new split in place of
    /// `target`. `false` if `target` isn't in this tree.
    pub(crate) fn split(&mut self, target: &T, new: &T, axis: Axis) -> bool {
        match self {
            Pane::Leaf(leaf) if leaf == target => {
                let leaf = leaf.clone();
                *self = Pane::Split(Split {
                    axis,
                    children: vec![Pane::Leaf(leaf), Pane::Leaf(new.clone())],
                    ratios: vec![0.5, 0.5],
                });
                true
            }
            Pane::Leaf(_) => false,
            Pane::Split(split) => {
                let position = split
                    .children
                    .iter()
                    .position(|child| matches!(child, Pane::Leaf(leaf) if leaf == target));
                if split.axis == axis
                    && let Some(index) = position
                {
                    let share = split.ratios[index] / 2.;
                    split.ratios[index] = share;
                    split.children.insert(index + 1, Pane::Leaf(new.clone()));
                    split.ratios.insert(index + 1, share);
                    return true;
                }
                split
                    .children
                    .iter_mut()
                    .any(|child| child.split(target, new, axis))
            }
        }
    }

    /// The tree without `view`; `None` if nothing is left. The neighbors share the freed space in
    /// proportion; a split left with one child is replaced by it, and a child split running the
    /// same way as its parent merges into it.
    pub(crate) fn without(self, target: &T) -> Option<Pane<T>> {
        let Pane::Split(Split {
            axis,
            children,
            ratios,
        }) = self
        else {
            return match self {
                Pane::Leaf(leaf) if leaf == *target => None,
                pane => Some(pane),
            };
        };
        let mut kept = Vec::with_capacity(children.len());
        let mut kept_ratios = Vec::with_capacity(children.len());
        for (child, ratio) in children.into_iter().zip(ratios) {
            match child.without(target) {
                Some(Pane::Split(inner)) if inner.axis == axis => {
                    kept_ratios.extend(inner.ratios.iter().map(|share| share * ratio));
                    kept.extend(inner.children);
                }
                Some(child) => {
                    kept.push(child);
                    kept_ratios.push(ratio);
                }
                None => {}
            }
        }
        match kept.len() {
            0 => None,
            1 => kept.pop(),
            _ => {
                let total: f32 = kept_ratios.iter().sum();
                for share in &mut kept_ratios {
                    *share /= total;
                }
                Some(Pane::Split(Split {
                    axis,
                    children: kept,
                    ratios: kept_ratios,
                }))
            }
        }
    }

    /// The split at a path of child indices from the root.
    pub(crate) fn split_at_mut(&mut self, path: &[usize]) -> Option<&mut Split<T>> {
        let Pane::Split(split) = self else {
            return None;
        };
        match path.split_first() {
            None => Some(split),
            Some((&index, rest)) => split.children.get_mut(index)?.split_at_mut(rest),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tree as text: `[a | [b / c]]` — `|` side by side, `/` one above another.
    fn shape(pane: &Pane<char>) -> String {
        match pane {
            Pane::Leaf(leaf) => leaf.to_string(),
            Pane::Split(split) => {
                let separator = match split.axis {
                    Axis::Horizontal => " | ",
                    Axis::Vertical => " / ",
                };
                let children: Vec<String> = split.children.iter().map(shape).collect();
                format!("[{}]", children.join(separator))
            }
        }
    }

    fn ratios(pane: &Pane<char>) -> Vec<f32> {
        match pane {
            Pane::Split(split) => split.ratios.clone(),
            Pane::Leaf(_) => Vec::new(),
        }
    }

    #[test]
    fn splits_along_the_same_axis_add_a_sibling() {
        let mut tree = Pane::Leaf('a');
        assert!(tree.split(&'a', &'b', Axis::Horizontal));
        assert!(tree.split(&'a', &'c', Axis::Horizontal));
        assert_eq!(shape(&tree), "[a | c | b]");
        assert_eq!(ratios(&tree), vec![0.25, 0.25, 0.5]);
        assert!(!tree.split(&'x', &'d', Axis::Horizontal));
    }

    #[test]
    fn splits_across_nest_a_new_split() {
        let mut tree = Pane::Leaf('a');
        tree.split(&'a', &'b', Axis::Horizontal);
        tree.split(&'b', &'c', Axis::Vertical);
        assert_eq!(shape(&tree), "[a | [b / c]]");
        let mut leaves = Vec::new();
        tree.leaves(&mut leaves);
        assert_eq!(leaves, vec!['a', 'b', 'c']);
        assert!(
            tree.split_at_mut(&[1])
                .is_some_and(|split| split.axis == Axis::Vertical)
        );
        assert!(tree.split_at_mut(&[0]).is_none());
    }

    #[test]
    fn removing_a_pane_gives_its_share_to_the_rest() {
        let mut tree = Pane::Leaf('a');
        tree.split(&'a', &'b', Axis::Horizontal);
        tree.split(&'a', &'c', Axis::Horizontal);
        let tree = tree.without(&'c').unwrap();
        assert_eq!(shape(&tree), "[a | b]");
        assert_eq!(ratios(&tree), vec![1. / 3., 2. / 3.]);
    }

    #[test]
    fn a_split_left_with_one_child_dissolves_into_its_parent() {
        let mut tree = Pane::Leaf('a');
        tree.split(&'a', &'b', Axis::Horizontal);
        tree.split(&'b', &'c', Axis::Vertical);
        tree.split(&'c', &'d', Axis::Horizontal);
        assert_eq!(shape(&tree), "[a | [b / [c | d]]]");
        // Without b, the vertical split holds only [c | d], which runs the same way as the root:
        // c and d join the root, sharing b's former half.
        let tree = tree.without(&'b').unwrap();
        assert_eq!(shape(&tree), "[a | c | d]");
        assert_eq!(ratios(&tree), vec![0.5, 0.25, 0.25]);
        let tree = tree.without(&'a').unwrap().without(&'c').unwrap();
        assert_eq!(shape(&tree), "d");
        assert!(tree.without(&'d').is_none());
    }
}
