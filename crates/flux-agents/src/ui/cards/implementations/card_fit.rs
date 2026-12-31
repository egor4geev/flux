//! What an approval's card gives up in a low chat. The facts are what the user decides by, so they
//! are all in sight; what will run gives way first, being the only part that scrolls.

use crate::ui::cards::{CardFit, CardParts, FACTS, NAMES, VALUES};

/// The message field with its strip and the gaps around the card; the field without the strip.
const FIELD: f32 = 178.;
const FIELD_ALONE: f32 = 142.;

/// The widest conversation, and what is at the sides of the card's text.
const COLUMN: f32 = 752.;
const CHAT_SIDES: f32 = 28.;
const CARD_SIDES: f32 = 30.;
const BOX_SIDES: f32 = 24.;

/// The card's edges, its head and the gap under it.
const EDGES: f32 = 28.;
const HEAD: f32 = 34.;

/// A row of answers with the gap over it, the words under them.
const ANSWERS: f32 = 44.;
const KEEPS: f32 = 26.;

/// The card's answers stand in one row, in two.
const ONE_ROW: f32 = 450.;
const TWO_ROWS: f32 = 320.;

const LINE: f32 = 20.;
const GAP: f32 = 10.;

/// "41 lines in all" under the code.
const TOTAL: f32 = 20.;

/// "Scroll to see everything" with the gap over it.
const BELOW: f32 = 26.;

/// Between the cards.
const BETWEEN: f32 = 16.;

/// What a tight card takes from the gaps around it: under it, and over it when a line stands there.
const CLOSER: f32 = 8.;

/// So much of what runs and of the facts is worth scrolling over the message field: with less the
/// card takes the field's place.
const SCROLLED: f32 = 80.;

/// Two lines of what runs and a bit of the next: with less the card is tight.
const TIGHT: f32 = 64.;

/// The letters of the text, a little wider than they are on the average.
const LETTER: f32 = 7.2;

/// The code's box: its padding, the most it takes, the least: two lines.
const CODE_EDGES: f32 = 8.;
const CODE_MOST: f32 = 188.;
const CODE_LEAST: f32 = 48.;

impl CardFit {
    /// How wide the code is in a chat of this width.
    pub(in crate::ui::cards) fn code_width(width: f32) -> f32 {
        inner(width) - BOX_SIDES
    }

    /// The first of these that shows all the facts in a chat of this size: everything; without the
    /// strip over the message field; without the words under the answers; over the field itself.
    pub(in crate::ui::cards) fn of(width: f32, height: f32, parts: &CardParts) -> Self {
        let inner = inner(width);
        let height = match parts.folded > 0. {
            true => height - parts.folded - BETWEEN,
            false => height,
        };
        let whole = parts.code.max(1) as f32 * LINE + CODE_EDGES;
        let least = whole.min(CODE_LEAST);
        let around = around_code(parts, inner);
        let ways = [
            (FIELD, true, true),
            (FIELD_ALONE, false, true),
            (FIELD_ALONE, false, false),
            (GAP, false, false),
        ];
        let ways = ways.map(|(taken, strip, keeps)| {
            let keeps = keeps && parts.keeps;
            let most = height - taken;
            let left = most - around - if keeps { KEEPS } else { 0. };
            let total = if whole > left { TOTAL } else { 0. };
            let code = (left - total).min(CODE_MOST);
            let fit = Self {
                most,
                code,
                cut: whole > code,
                strip,
                keeps,
                scrolls: false,
                tight: false,
            };
            (fit, code >= least)
        });
        if let Some((fit, _)) = ways.iter().find(|(_, fits)| *fits) {
            return *fit;
        }
        let [.., (beside, _), (over, _)] = ways;
        let still = EDGES + HEAD + BELOW + stops_height(parts, inner) + answers_height(inner);
        let way = match beside.most - still >= SCROLLED {
            true => beside,
            false => over,
        };
        let code = whole.min(CODE_LEAST);
        let tight = way.most - still < TIGHT;
        let closer = match (tight, parts.folded > 0.) {
            (false, _) => 0.,
            (true, false) => CLOSER,
            (true, true) => 2. * CLOSER,
        };
        Self {
            most: way.most + closer,
            code,
            cut: whole > code,
            scrolls: true,
            tight,
            ..way
        }
    }
}

/// How wide the card's text is in a chat of this width.
fn inner(width: f32) -> f32 {
    (width - CHAT_SIDES).min(COLUMN) - CARD_SIDES
}

/// What has to stop, with the gap over it.
fn stops_height(parts: &CardParts, inner: f32) -> f32 {
    parts.stops.map_or(0., |words| {
        rows(words, inner - BOX_SIDES - 20., LETTER) * LINE + 14. + GAP
    })
}

fn answers_height(inner: f32) -> f32 {
    let rows = match inner {
        ONE_ROW.. => 1.,
        TWO_ROWS.. => 2.,
        _ => 3.,
    };
    rows * ANSWERS
}

/// Everything in the card but the code and the words under the answers.
fn around_code(parts: &CardParts, inner: f32) -> f32 {
    let beside = inner - BOX_SIDES - NAMES - GAP;
    let facts = parts.facts.iter().take(FACTS).map(|value| {
        let lines = match beside >= VALUES {
            true => rows(*value, beside, LETTER),
            false => 1. + rows(*value, inner - BOX_SIDES, LETTER),
        };
        lines * LINE + 5.
    });
    let facts = match parts.facts.is_empty() {
        true => 0.,
        false => facts.sum::<f32>() + 15. + GAP,
    };
    EDGES + HEAD + facts + stops_height(parts, inner) + answers_height(inner)
}

/// How many lines so many letters take.
fn rows(letters: usize, width: f32, letter: f32) -> f32 {
    (letters as f32 * letter / width.max(letter)).ceil().max(1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(code: usize, facts: usize) -> CardParts {
        CardParts {
            code,
            facts: vec![16; facts],
            stops: Some(36),
            keeps: true,
            folded: 0.,
        }
    }

    #[test]
    fn a_long_command_gives_way_to_eight_facts_in_an_ordinary_window() {
        let fit = CardFit::of(860., 700., &parts(41, 8));
        assert!(fit.strip && fit.keeps && !fit.scrolls);
        assert!(fit.code < CODE_MOST && fit.code >= CODE_LEAST, "{fit:?}");
        // With fewer facts the command has all the room it ever takes.
        assert_eq!(CardFit::of(860., 700., &parts(41, 3)).code, CODE_MOST);
    }

    #[test]
    fn over_an_open_panel_a_long_command_is_two_lines_before_a_fact_is_out_of_sight() {
        let fit = CardFit::of(913., 384., &parts(41, 5));
        assert!(!fit.scrolls && fit.code >= CODE_LEAST, "{fit:?}");
        let lower = CardFit::of(913., 300., &parts(41, 5));
        assert!(lower.scrolls && lower.code == CODE_LEAST, "{lower:?}");
    }

    #[test]
    fn a_low_chat_gives_up_the_strip_then_the_words_then_the_field() {
        let given = [560., 500., 475., 410., 250.].map(|height| {
            let fit = CardFit::of(860., height, &parts(1, 5));
            (fit.strip, fit.keeps, height - fit.most, fit.scrolls)
        });
        assert_eq!(
            given,
            [
                (true, true, FIELD, false),
                (false, true, FIELD_ALONE, false),
                (false, false, FIELD_ALONE, false),
                (false, false, GAP, false),
                (false, false, GAP, true),
            ]
        );
    }

    #[test]
    fn values_that_wrap_and_other_questions_take_their_room() {
        let mut parts = parts(41, 6);
        let alone = CardFit::of(860., 640., &parts).code;
        parts.folded = 36.;
        assert!(CardFit::of(860., 640., &parts).code < alone);
        parts.folded = 0.;
        parts.facts[2] = 300;
        assert!(CardFit::of(860., 640., &parts).code < alone);
    }

    #[test]
    fn a_command_cut_by_its_box_always_says_so() {
        // One line of 300 letters wraps to four; the chat is low.
        let fit = CardFit::of(913., 384., &parts(4, 5));
        assert!(fit.cut && fit.code < 88., "{fit:?}");
        assert!(!CardFit::of(860., 700., &parts(4, 3)).cut);
        assert!(CardFit::of(860., 200., &parts(4, 5)).cut);
    }

    #[test]
    fn a_card_that_scrolls_keeps_the_message_field_while_it_can() {
        let mut parts = parts(1, 4);
        parts.facts.push(360);
        let low = CardFit::of(393., 480., &parts);
        assert!(low.scrolls && 480. - low.most == FIELD_ALONE, "{low:?}");
        let lowest = CardFit::of(393., 310., &parts);
        assert!(lowest.scrolls && 310. - lowest.most == GAP, "{lowest:?}");
        assert!(!low.tight && !lowest.tight);
    }

    #[test]
    fn at_the_largest_scale_the_warning_and_the_answers_get_tighter() {
        assert!(CardFit::of(293., 290., &parts(2, 4)).tight);
        assert!(!CardFit::of(860., 300., &parts(41, 5)).tight);
        // Under the line of another question the tight card moves closer to it.
        let mut beside = parts(2, 4);
        beside.folded = 36.;
        let fit = CardFit::of(293., 290., &beside);
        assert_eq!(fit.most, 290. - 36. - BETWEEN - GAP + 2. * CLOSER);
    }
}
