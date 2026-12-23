/// `text` cut in the middle to `max` characters: both ends of a long path say more than its middle.
/// `positions` (of matched characters) move with it; those cut out go.
pub(in crate::search) fn elide_middle(
    text: &str,
    positions: &[usize],
    max: usize,
) -> (String, Vec<usize>) {
    let count = text.chars().count();
    let max = max.max(3);
    if count <= max {
        return (text.to_string(), positions.to_vec());
    }
    let head = (max - 1) / 2;
    let tail = count - (max - 1 - head);
    let mut cut: String = text.chars().take(head).collect();
    cut.push('…');
    cut.extend(text.chars().skip(tail));
    let positions = positions
        .iter()
        .filter(|&&position| position < head || position >= tail)
        .map(|&position| match position < head {
            true => position,
            false => position - tail + head + 1,
        })
        .collect();
    (cut, positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_path_keeps_both_ends_and_their_matches() {
        assert_eq!(
            elide_middle("src/ui", &[0, 5], 6),
            ("src/ui".into(), vec![0, 5])
        );
        let (text, positions) = elide_middle("abcdefghij", &[0, 4, 9], 5);
        assert_eq!(text, "ab…ij");
        // The match in the middle is gone; the last one is on its character.
        assert_eq!(positions, [0, 4]);
        // Characters, not bytes.
        assert_eq!(elide_middle("заметки", &[6], 5), ("за…ки".into(), vec![4]));
        assert_eq!(elide_middle("abcdef", &[], 0).0, "a…f");
    }
}
