use std::fmt::Write as _;
use std::path::Path;

use flux_dap::{DebugState, DebugThread, Place, StackFrame, ThreadId};
use flux_platform::PathStyle;

use crate::debug::model::debugger::Session;
use crate::debug::model::for_agents::{state_words, thread_words};

/// The threads, and the calls of `thread`, else of the one in front. Calls of libraries that follow
/// one another are one line.
pub(crate) fn stack_text(session: &Session, thread: Option<ThreadId>) -> Result<String, String> {
    let state = session.state();
    let threads = state.threads();
    let shown = match thread {
        Some(id) if threads.iter().any(|thread| thread.id == id) => Some(id),
        Some(id) => {
            return Err(format!(
                "There is no thread {}. Leave thread_id out to see the threads.",
                id.0
            ));
        }
        None => state.selected_thread(),
    };
    let mut text = String::new();
    for thread in threads {
        let _ = writeln!(
            text,
            "thread_id: {} {} ({})",
            thread.id.0,
            thread.name,
            thread_words(thread.stop.as_ref())
        );
        if Some(thread.id) == shown && thread.stop.is_some() {
            write_calls(&mut text, state, thread, &session.request().root);
        }
    }
    if text.is_empty() {
        text = format!("state: {}\n", state_words(session.status()));
    }
    Ok(text)
}

/// The calls to ask the debugger for so that the text of `thread` has `enough` bytes: the thread and
/// the first call that isn't known. None — there are enough, or no more.
pub(crate) fn missing_calls(
    session: &Session,
    thread: Option<ThreadId>,
    enough: usize,
) -> Option<(ThreadId, usize)> {
    let state = session.state();
    let id = thread.or_else(|| state.selected_thread())?;
    let stands = |thread: &DebugThread| thread.id == id && thread.stop.is_some();
    let known = state.frames(id).len();
    let more = known == 0 || state.has_more_frames(id);
    let missing = more && state.threads().iter().any(stands);
    let short = || stack_text(session, thread).is_ok_and(|text| text.len() < enough);
    (missing && short()).then_some((id, known))
}

fn write_calls(text: &mut String, state: &DebugState, thread: &DebugThread, root: &Path) {
    let mut of_libraries: Vec<&StackFrame> = Vec::new();
    for call in state.frames(thread.id).iter().filter(|call| !call.label) {
        if call.library {
            of_libraries.push(call);
            continue;
        }
        write_libraries(text, &mut of_libraries);
        let _ = write!(text, "frame_id: {} {}", call.id.0, call.name);
        let place = call.place.as_ref().map(|place| place_words(place, root));
        if let Some(place) = place.or_else(|| call.source.clone()) {
            let _ = write!(text, " {place}");
        }
        text.push('\n');
    }
    write_libraries(text, &mut of_libraries);
}

fn write_libraries(text: &mut String, calls: &mut Vec<&StackFrame>) {
    match calls.as_slice() {
        [] => {}
        [call] => {
            let _ = writeln!(text, "(library: frame_id {} {})", call.id.0, call.name);
        }
        [first, .., last] => {
            let _ = writeln!(
                text,
                "({} calls of libraries: frame_id {} {} … {} {})",
                calls.len(),
                first.id.0,
                first.name,
                last.id.0,
                last.name
            );
        }
    }
    calls.clear();
}

/// `src/app.js:12:5`, counted from 1; the path from the project when it is in it.
pub(in crate::debug::model::for_agents) fn place_words(place: &Place, root: &Path) -> String {
    let path = place.path.strip_prefix(root).unwrap_or(&place.path);
    let path = path.to_string_lossy();
    let path = PathStyle::NATIVE.slashed(&path);
    format!("{path}:{}:{}", place.line + 1, place.column + 1)
}
