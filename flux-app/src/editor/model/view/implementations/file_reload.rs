//! A file read again from disk: where a position goes.

/// Where a position of the text before a reload is after it, `range` (of the old text) replaced
/// by `inserted` characters: before the change it stays, after it (or where text was only
/// inserted) it moves along, inside it keeps its offset within what is there now.
pub(in crate::editor) fn reloaded_position(
    pos: usize,
    range: &std::ops::Range<usize>,
    inserted: usize,
) -> usize {
    if pos >= range.end {
        pos - range.end + range.start + inserted
    } else if pos <= range.start {
        pos
    } else {
        pos.min(range.start + inserted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_before_after_and_inside_a_reloaded_change() {
        // 4..8 replaced by 2 characters.
        assert_eq!(reloaded_position(2, &(4..8), 2), 2);
        assert_eq!(reloaded_position(10, &(4..8), 2), 8);
        assert_eq!(reloaded_position(5, &(4..8), 2), 5);
        assert_eq!(reloaded_position(7, &(4..8), 2), 6);
        // Text only inserted at 4: a position there moves along.
        assert_eq!(reloaded_position(4, &(4..4), 3), 7);
    }
}
