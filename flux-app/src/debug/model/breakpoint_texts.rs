//! What a breakpoint looks like and what is said about it.

use flux_dap::{Breakpoint, BreakpointAnswer, BreakpointKind};

use crate::debug::model::core_words::core_words;
use crate::editor::api::BreakpointSign;
use crate::i18n::{tr, trf};

/// `answer` — the debugger's, while something is debugged.
pub(in crate::debug) fn sign(
    breakpoint: &Breakpoint,
    answer: Option<&BreakpointAnswer>,
) -> BreakpointSign {
    if !breakpoint.enabled {
        return BreakpointSign::Off;
    }
    if answer.is_some_and(|answer| !answer.verified) {
        return BreakpointSign::Refused;
    }
    match breakpoint.kind() {
        BreakpointKind::Plain => BreakpointSign::Plain,
        BreakpointKind::Conditional => BreakpointSign::Conditional,
        BreakpointKind::Logpoint => BreakpointSign::Message,
    }
}

/// What it is and what is written in it, a line for each.
pub(in crate::debug) fn about(
    breakpoint: &Breakpoint,
    muted: bool,
    answer: Option<&BreakpointAnswer>,
) -> String {
    let mut lines = written(breakpoint);
    if lines.is_empty() {
        lines.push(tr("Breakpoint").to_string());
    }
    if !breakpoint.enabled {
        lines.push(tr("The breakpoint is off").to_string());
    } else if muted {
        lines.push(tr("All breakpoints are muted").to_string());
    }
    if let Some(answer) = answer.filter(|answer| !answer.verified) {
        lines.push(match &answer.message {
            Some(reason) => trf("The debugger didn’t set it: {0}", &[&core_words(reason)]),
            None => tr("The debugger hasn’t set it yet").to_string(),
        });
    }
    if let Some(line) = answer.and_then(|answer| stops_at(breakpoint, answer)) {
        let number = (line + 1).to_string();
        lines.push(trf("The debugger will stop at line {0}", &[&number]));
    }
    lines.join("\n")
}

/// The line the debugger took instead of the breakpoint's own, which has no code.
fn stops_at(breakpoint: &Breakpoint, answer: &BreakpointAnswer) -> Option<usize> {
    let asked = breakpoint.enabled && answer.verified;
    answer.line.filter(|line| asked && *line != breakpoint.line)
}

/// What is written in it, in a line of a list; nothing — it is a plain one.
pub(in crate::debug) fn in_line(breakpoint: &Breakpoint) -> String {
    let details = &breakpoint.details;
    let only = [&details.condition, &details.hits, &details.message];
    let mut only = only.into_iter().flatten();
    match (only.next(), only.next()) {
        // The shape beside it says what it is.
        (Some(text), None) if details.hits.is_none() => text.clone(),
        _ => written(breakpoint).join(" · "),
    }
}

fn written(breakpoint: &Breakpoint) -> Vec<String> {
    let details = &breakpoint.details;
    [
        (&details.condition, "Condition: {0}"),
        (&details.hits, "Every pass: {0}"),
        (&details.message, "Message: {0}"),
    ]
    .into_iter()
    .filter_map(|(text, words)| text.as_ref().map(|text| trf(words, &[text])))
    .collect()
}

#[cfg(test)]
mod tests {
    use flux_dap::{BreakpointDetails, BreakpointId};

    use super::*;

    fn breakpoint(condition: &str, hits: &str, message: &str) -> Breakpoint {
        let text = |text: &str| (!text.is_empty()).then(|| text.to_string());
        Breakpoint {
            id: BreakpointId(1),
            path: "/a.py".into(),
            line: 0,
            enabled: true,
            details: BreakpointDetails {
                condition: text(condition),
                hits: text(hits),
                message: text(message),
            },
        }
    }

    #[test]
    fn a_breakpoint_says_what_is_written_in_it() {
        assert_eq!(about(&breakpoint("", "", ""), false, None), "Breakpoint");
        let mut asks = breakpoint("total > 3", ">= 3", "");
        assert_eq!(
            about(&asks, false, None),
            "Condition: total > 3\nEvery pass: >= 3"
        );
        assert_eq!(in_line(&asks), "Condition: total > 3 · Every pass: >= 3");
        asks.enabled = false;
        assert!(about(&asks, true, None).ends_with("\nThe breakpoint is off"));
        assert_eq!(in_line(&breakpoint("total > 3", "", "")), "total > 3");
        assert_eq!(in_line(&breakpoint("", ">= 3", "")), "Every pass: >= 3");
        assert_eq!(in_line(&breakpoint("", "", "")), "");
    }

    #[test]
    fn a_breakpoint_taken_at_another_line_names_it() {
        let mut plain = breakpoint("", "", "");
        let taken = |line| BreakpointAnswer {
            verified: true,
            line,
            message: None,
        };
        let moved = about(&plain, false, Some(&taken(Some(4))));
        assert_eq!(moved, "Breakpoint\nThe debugger will stop at line 5");
        assert_eq!(sign(&plain, Some(&taken(Some(4)))), BreakpointSign::Plain);
        for same in [None, Some(0)] {
            assert_eq!(about(&plain, false, Some(&taken(same))), "Breakpoint");
        }
        plain.enabled = false;
        assert!(about(&plain, false, Some(&taken(Some(4)))).ends_with("is off"));
    }

    #[test]
    fn a_refused_breakpoint_is_a_ring_with_the_reason() {
        let mut plain = breakpoint("", "", "");
        let refused = BreakpointAnswer {
            message: Some("no code here".to_string()),
            ..BreakpointAnswer::default()
        };
        assert_eq!(sign(&plain, Some(&refused)), BreakpointSign::Refused);
        assert!(about(&plain, false, Some(&refused)).ends_with("no code here"));
        plain.enabled = false;
        assert_eq!(sign(&plain, Some(&refused)), BreakpointSign::Off);
    }
}
