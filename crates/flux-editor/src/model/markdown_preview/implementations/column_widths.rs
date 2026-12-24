//! How wide a table's columns are.

/// The columns' widths in `room`: each as wide as its longest cell while all of them fit, as in a
/// browser. Otherwise each starts at its longest word; what is left goes first to the columns that
/// ask for little — a number doesn't wrap beside a long sentence — and the long ones share the rest
/// by what they ask for. Too narrow even for the words, the table is wider than its room and scrolls.
/// `columns` — the longest word and the longest cell of each.
pub fn column_widths(columns: &[(f32, f32)], room: f32) -> Vec<f32> {
    let asks = |column: usize| columns[column].1 - columns[column].0;
    let mut widths: Vec<f32> = columns.iter().map(|(least, _)| *least).collect();
    let mut left = (room - widths.iter().sum::<f32>()).max(0.);
    let mut open: Vec<usize> = (0..columns.len()).collect();
    while !open.is_empty() {
        let share = left / open.len() as f32;
        let Some(at) = open.iter().position(|column| asks(*column) <= share) else {
            break;
        };
        let column = open.swap_remove(at);
        widths[column] += asks(column);
        left -= asks(column);
    }
    let asked: f32 = open.iter().map(|column| asks(*column)).sum();
    for column in open {
        // Whole pixels: the lines between the columns stay sharp.
        widths[column] = (widths[column] + left * asks(column) / asked).floor();
    }
    widths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_as_wide_as_its_cells_while_they_fit() {
        assert_eq!(column_widths(&[(40., 60.), (80., 120.)], 400.), [60., 120.]);
    }

    #[test]
    fn a_long_column_wraps_and_a_short_one_does_not() {
        // The numbers stay on one line, the sentence takes what is left.
        let widths = column_widths(&[(40., 90.), (60., 900.)], 400.);
        assert_eq!(widths, [90., 310.]);
        // Two sentences: by what they ask for.
        let widths = column_widths(&[(50., 250.), (50., 450.)], 400.);
        assert_eq!(widths, [150., 250.]);
    }

    #[test]
    fn a_table_wider_than_its_room_keeps_its_words() {
        assert_eq!(
            column_widths(&[(200., 300.), (300., 300.)], 400.),
            [200., 300.]
        );
        assert!(column_widths(&[], 400.).is_empty());
    }
}
