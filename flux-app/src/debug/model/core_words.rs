//! The phrases the core says by itself. They come among the words of the debugger and the program,
//! which are shown as they are, whatever they coincide with.

use crate::i18n::tr;

const PHRASES: &[&str] = &[
    "[Output dropped]",
    "Child debugger disconnected",
    "Child debugger timed out",
    "Could not start child debugger",
    "The page could not be opened in the browser. Is Chrome or Edge installed?",
    "Conditional breakpoints are unsupported",
    "Hit counts are unsupported",
    "Logpoints are unsupported",
    "Variables expired",
    "Frame expired",
    "Frame unavailable",
    "Debugger stopped unexpectedly",
    "Missing adapter",
    "Missing pipes",
    "Missing child adapter port",
    "Unknown child adapter host",
    "Request refused",
    "Request timed out",
    "Launching in a terminal is unavailable. Use the internal console.",
    "This client does not support the requested operation",
];

/// A phrase of the core in the user's language; the words of others as they came.
pub(crate) fn core_words(text: &str) -> &str {
    match PHRASES.contains(&text) {
        true => tr(text),
        false => text,
    }
}
