use unicode_segmentation::UnicodeSegmentation;

use crate::model::fuzzy::Haystack;

/// nucleo indices → `char` indices into `text`, ascending, without duplicates.
pub(in crate::model::fuzzy) fn char_positions(
    text: &str,
    indices: &mut Vec<u32>,
    haystack: Haystack,
) -> Vec<usize> {
    indices.sort_unstable();
    indices.dedup();
    if text.is_ascii() {
        return indices.iter().map(|&i| i as usize).collect();
    }
    let graphemes: Vec<(usize, &str)> = text.grapheme_indices(true).collect();
    let by_bytes = haystack == Haystack::Str
        && graphemes
            .iter()
            .all(|(_, g)| g.chars().next().is_some_and(|c| c.is_ascii()));
    let char_at_byte = |byte: usize| text[..byte.min(text.len())].chars().count();
    indices
        .iter()
        .filter_map(|&i| {
            let i = i as usize;
            if by_bytes {
                text.is_char_boundary(i).then(|| char_at_byte(i))
            } else {
                graphemes.get(i).map(|&(byte, _)| char_at_byte(byte))
            }
        })
        .collect()
}
