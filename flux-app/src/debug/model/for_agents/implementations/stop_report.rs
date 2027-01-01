use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use flux_dap::{DebugStatus, FrameId, StackFrame, StopReason};

use crate::debug::model::debugger::Session;
use crate::debug::model::for_agents::{StopReport, place_words, reason_words, state_words};
use crate::debug::model::states::exception_words;

/// So many calls of the project come with a stop.
const CALLS: usize = 5;

/// A debugger that hasn't moved the program for so long won't.
const REFUSED: Duration = Duration::from_secs(5);

/// The text of an exception may be a whole page.
const MAX_EXCEPTION_CHARS: usize = 2_000;

/// A longer file isn't read for three of its lines.
const MAX_SOURCE_BYTES: u64 = 16 * 1024 * 1024;

impl StopReport {
    /// Where the program has come to since it stood at the call `previous`. None — it is on its way,
    /// and there is time to wait: `late` — there isn't, it is told as it is.
    pub(crate) fn of(session: &Session, previous: Option<FrameId>, late: bool) -> Option<Self> {
        let stands = session.stands_at();
        let mut report = Self {
            text: format!("debug_id: {}\nstate: ", session.number()),
            place: None,
        };
        match session.status() {
            status @ (DebugStatus::Ended { .. } | DebugStatus::Failed(_)) => {
                report.text.push_str(&state_words(status));
            }
            DebugStatus::Paused if stands.is_some() && stands != previous => {
                report.text.push_str("paused");
                report.add_stop(session);
            }
            DebugStatus::Paused if has_not_moved(session, previous, late) => {
                report.text.push_str(
                    "paused\nnote: the debugger didn't move the program, it stands where it was",
                );
                report.add_stop(session);
            }
            _ if !late => return None,
            // It was told to go a moment ago, or its calls are still coming.
            DebugStatus::Paused => {
                report.text.push_str(&state_words(&DebugStatus::Running));
            }
            status => report.text.push_str(&state_words(status)),
        }
        Some(report)
    }

    /// Why it stands, where, and the project's calls that led there.
    fn add_stop(&mut self, session: &Session) {
        let state = session.state();
        let Some(thread) = state.selected_thread() else {
            return;
        };
        let stop = state.threads().iter().find(|known| known.id == thread);
        if let Some(stop) = stop.and_then(|thread| thread.stop.as_ref()) {
            let _ = write!(self.text, "\nreason: {}", reason_words(&stop.reason));
            let words = stop.text.as_deref().map(exception_words);
            if let Some(words) = words.filter(|words| !words.is_empty()) {
                let key = match stop.reason {
                    StopReason::Exception => "exception",
                    _ => "details",
                };
                let words: String = words.chars().take(MAX_EXCEPTION_CHARS).collect();
                let _ = write!(self.text, "\n{key}: {words}");
            }
        }
        let root = &session.request().root;
        let calls = state.frames(thread).iter().filter(|call| !call.label);
        let line = |call: &StackFrame| {
            let place = call.place.as_ref();
            let place = place.map(|place| place_words(place, root));
            [
                format!("frame_id: {}", call.id.0),
                call.name.clone(),
                place.unwrap_or_default(),
            ]
            .join(" ")
            .trim_end()
            .to_string()
        };
        if let Some(top) = calls.clone().next() {
            let _ = write!(self.text, "\nat: {}", line(top));
        }
        let own = |call: &&StackFrame| {
            let place = call.place.as_ref();
            !call.library && place.is_some_and(|place| place.path.starts_with(root))
        };
        self.place = calls.clone().find(own).and_then(|call| call.place.clone());
        let called_from: Vec<String> = calls
            .skip(1)
            .filter(own)
            .take(CALLS - 1)
            .map(line)
            .collect();
        if !called_from.is_empty() {
            let _ = write!(self.text, "\ncalled from:\n{}", called_from.join("\n"));
        }
    }

    /// The text with the line of the code the program stands at and its neighbors. Reads the file:
    /// only one of the project.
    pub(crate) fn with_code(self, root: &Path) -> String {
        let code = self.place.and_then(|place| {
            let path = place.path.canonicalize().ok()?;
            let of_project = root.canonicalize().is_ok_and(|root| path.starts_with(root));
            let about = path.metadata().ok()?;
            if !of_project || !about.is_file() || about.len() > MAX_SOURCE_BYTES {
                return None;
            }
            let source = std::fs::read_to_string(path).ok()?;
            Some(format!(
                "\ncode: {}{}",
                place_words(&place, root),
                neighbors(&source, place.line)
            ))
        });
        self.text + &code.unwrap_or_default()
    }
}

/// It was told to go from the call `previous` and still stands there.
fn has_not_moved(session: &Session, previous: Option<FrameId>, late: bool) -> bool {
    match session.waits_to_go() {
        Some(waits) => waits >= REFUSED,
        None => late && previous.is_some() && session.stands_at() == previous,
    }
}

/// The line and the two next to it, each with its number; `>` marks the line itself.
fn neighbors(source: &str, line: usize) -> String {
    let mut text = String::new();
    let lines = source.lines().enumerate();
    for (at, code) in lines.skip(line.saturating_sub(1)).take(line.min(1) + 2) {
        let mark = if at == line { '>' } else { ' ' };
        let code: String = code.chars().take(300).collect();
        let _ = write!(text, "\n{mark}{:>5} | {code}", at + 1);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_comes_with_its_neighbors() {
        let source = "one\ntwo\nthree\nfour\n";
        assert_eq!(
            neighbors(source, 1),
            "\n     1 | one\n>    2 | two\n     3 | three"
        );
        assert_eq!(neighbors(source, 0), "\n>    1 | one\n     2 | two");
        assert_eq!(neighbors(source, 3), "\n     3 | three\n>    4 | four");
        assert_eq!(neighbors(source, 9), "");
    }
}
