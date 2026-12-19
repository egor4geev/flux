use crate::base::region_guard::{Refusal, Verdict};

/// Follows the block of the country check in force (part «Флаг страны»): its refusal while Claude
/// is blocked, kept while the country is checked again after it; `None` once Claude may go, or
/// while a check runs that no block came before (Flux has just started).
pub(crate) fn follow_block(kept: &mut Option<Refusal>, verdict: &Verdict) {
    match verdict.refusal() {
        Some(refusal) => *kept = Some(refusal),
        None if *verdict != Verdict::Checking => *kept = None,
        None => {}
    }
}

/// The byte offset of character `index` in `text`.
pub(in crate::agents) fn char_byte(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(byte, _)| byte)
}

#[test]
fn checking_preserves_a_refusal_until_the_check_is_off() {
    let mut kept = Some(Refusal { country: None });
    follow_block(&mut kept, &Verdict::Checking);
    assert!(kept.is_some());
    follow_block(&mut kept, &Verdict::Off);
    assert!(kept.is_none());
}

#[test]
fn character_offsets_count_multibyte_text_and_stop_at_the_end() {
    assert_eq!(char_byte("猫x", 1), 3);
    assert_eq!(char_byte("猫x", 5), 4);
}
