use crate::base::model::selection::{Point, Selection};

impl Selection {
    /// The selection's start and end, in order.
    pub fn range(&self) -> (Point, Point) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::selection::range_in;

    fn point(text: usize, byte: usize) -> Point {
        Point { text, byte }
    }

    #[test]
    fn a_selection_covers_the_texts_between_its_ends() {
        let (start, end) = (point(1, 3), point(3, 2));
        assert_eq!(range_in(start, end, 0, 10), None);
        assert_eq!(range_in(start, end, 1, 10), Some(3..10));
        assert_eq!(range_in(start, end, 2, 5), Some(0..5));
        assert_eq!(range_in(start, end, 3, 10), Some(0..2));
        assert_eq!(range_in(start, end, 4, 10), None);
        assert_eq!(range_in(point(0, 2), point(0, 6), 0, 4), Some(2..4));
        assert_eq!(range_in(point(0, 2), point(0, 2), 0, 4), None);
    }

    #[test]
    fn a_selection_backwards_has_the_same_range() {
        let selection = Selection {
            entry: 1,
            anchor: point(2, 1),
            head: point(0, 4),
            dragging: false,
        };
        assert_eq!(selection.range(), (point(0, 4), point(2, 1)));
    }
}
