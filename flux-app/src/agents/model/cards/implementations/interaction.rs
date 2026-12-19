use std::path::Path;
use std::time::{Duration, Instant};

use flux_agent::session::{Pending, PendingKind};
use gpui::{ClickEvent, Keystroke};

use crate::agents::model::cards::{CardState, Choice, rows};
use crate::base::markdown;

/// How long a card ignores picks (clicks on its rows and buttons, ↵, the number keys, space, Esc)
/// after it appears, after its question changes and after it gets the keys from an answered card.
/// A click or a key meant for what was there a moment before — the second click of a double click
/// on an option, ↵ pressed twice, a space typed as the question pops up under the user's hands —
/// would answer what has just taken its place (the next question, the card below).
const SETTLE: Duration = Duration::from_millis(400);

pub(in crate::agents) fn new_card(pending: &Pending) -> CardState {
    let rows = rows(pending, Path::new(""));
    let highlighted = if pending.default_to_no {
        rows.iter()
            .position(|row| row.choice == Choice::Deny)
            .unwrap_or(0)
    } else {
        0
    };
    let questions = match &pending.kind {
        PendingKind::Questions(questions) => questions.len(),
        _ => 0,
    };
    CardState {
        highlighted,
        field: None,
        step: 0,
        chosen: vec![Vec::new(); questions],
        other: vec![None; questions],
        shown: Some(Instant::now()),
    }
}

/// Whether a card shown at `shown` takes picks at `now`: [`SETTLE`] has passed.
pub(in crate::agents) fn settled(shown: Option<Instant>, now: Instant) -> bool {
    shown.is_none_or(|shown| now.saturating_duration_since(shown) >= SETTLE)
}

/// The click that brings an inactive window forward (macOS hands it to the view under the
/// mouse): it only activates the window, never answers.
pub(in crate::agents) fn activating(event: &ClickEvent) -> bool {
    event.first_focus()
}

/// Whether space ticks the highlighted row: only on a question with several answers — on one
/// with a single answer, or on a permission, an edit or a plan, a space typed as the card appears
/// would answer it.
pub(in crate::agents) fn space_toggles(pending: &Pending, step: usize) -> bool {
    match &pending.kind {
        PendingKind::Questions(questions) => questions
            .get(step.min(questions.len().saturating_sub(1)))
            .is_some_and(|question| question.multi_select),
        _ => false,
    }
}

/// The text a key types, if it types any: not with ⌘, ⌃ or fn, not Tab, ⌫ or the arrows.
pub(in crate::agents) fn typed_text(keystroke: &Keystroke) -> Option<&str> {
    let modifiers = &keystroke.modifiers;
    if modifiers.platform || modifiers.control || modifiers.function {
        return None;
    }
    keystroke
        .key_char
        .as_deref()
        .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
}

/// Parses and highlights a plan on the background executor.
pub(in crate::agents) fn highlighted_blocks(
    plan: String,
    scopes: Vec<String>,
) -> Vec<markdown::Block> {
    let mut blocks = markdown::parse(&plan);
    markdown::highlight(&mut blocks, None, &scopes);
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_keeps_headings_and_code() {
        let blocks = highlighted_blocks("# Plan\n\n```\nstep\n```".into(), Vec::new());
        assert!(matches!(
            blocks.as_slice(),
            [markdown::Block::Heading(_), markdown::Block::Code(_)]
        ));
    }

    #[test]
    fn a_card_takes_picks_once_settled() {
        let shown = Instant::now();
        assert!(!settled(Some(shown), shown));
        assert!(!settled(Some(shown), shown + SETTLE / 2));
        assert!(settled(Some(shown), shown + SETTLE));
        // A clock read before the card was shown doesn't count as settled time.
        assert!(!settled(Some(shown + SETTLE), shown));
        assert!(settled(None, shown));
    }

    #[test]
    fn typed_keys_are_printable_characters() {
        let key = |source: &str| Keystroke::parse(source).unwrap().with_simulated_ime();
        assert_eq!(typed_text(&key("a")), Some("a"));
        assert_eq!(typed_text(&key("shift-a")), Some("A"));
        assert_eq!(typed_text(&key("a->п")), Some("п"));
        assert_eq!(typed_text(&key(",")), Some(","));
        for source in [
            "cmd-a",
            "ctrl-a",
            "fn-a",
            "tab",
            "enter",
            "backspace",
            "left",
        ] {
            assert_eq!(typed_text(&key(source)), None, "{source}");
        }
    }

    #[test]
    fn the_activating_click_is_only_that() {
        let click = |first_mouse: bool| {
            ClickEvent::Mouse(gpui::MouseClickEvent {
                down: gpui::MouseDownEvent {
                    first_mouse,
                    ..Default::default()
                },
                up: Default::default(),
            })
        };
        assert!(activating(&click(true)));
        assert!(!activating(&click(false)));
    }
}
