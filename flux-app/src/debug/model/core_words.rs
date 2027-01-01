//! The phrases the core and the window's debugger say by themselves. They come among the words of the
//! adapter and the program, which are shown as they are, whatever they coincide with.

use crate::i18n::tr;

const PHRASES: &[&str] = &[
    "The program has no debug information: breakpoints won't stop in it. Build it with -g, and don't strip it",
    "The program has no debug information: breakpoints won't stop in it. Add debug = true to its profile in Cargo.toml",
    "Cargo hasn't told the variables of the program: those of [env] and of build.rs may be missing",
    "Chrome or Edge isn't installed: only the server is debugged, not the page",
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
    "The debugger hasn't confirmed the breakpoints in 2 seconds: the program goes on, and may pass them",
    ".flux/debug.toml has changed since the start was approved",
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

/// `text` in lines of at most so many `columns`, broken between words: a screen breaks a line wherever
/// it ends. A word longer than a line is left for the screen to break.
pub(crate) fn in_lines(text: &str, columns: usize) -> String {
    let mut wrapped = String::with_capacity(text.len());
    for (index, line) in text.lines().enumerate() {
        if index > 0 {
            wrapped.push('\n');
        }
        // An indent alone isn't worth a line.
        let (mut used, mut has_words) = (0, false);
        for word in line.split_inclusive(' ') {
            let letters = word.trim_end().chars().count();
            if has_words && used + letters > columns {
                wrapped.truncate(wrapped.trim_end_matches(' ').len());
                wrapped.push('\n');
                (used, has_words) = (0, false);
            }
            wrapped.push_str(word);
            used += word.chars().count();
            has_words |= letters > 0;
        }
    }
    wrapped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_between_words() {
        let words = "Could not find the debugger for «Программа», see /a/long/path/without/spaces";
        assert_eq!(
            in_lines(words, 20),
            "Could not find the\ndebugger for\n«Программа», see\n/a/long/path/without/spaces"
        );
        // Its own lines and indents stay.
        assert_eq!(
            in_lines("Error:\n    at main.js:7", 40),
            "Error:\n    at main.js:7"
        );
        assert_eq!(in_lines("\n    /a/long/path", 9), "\n    /a/long/path");
        assert_eq!(in_lines("", 20), "");
        assert_eq!(in_lines("one two", 3), "one\ntwo");
    }
}
