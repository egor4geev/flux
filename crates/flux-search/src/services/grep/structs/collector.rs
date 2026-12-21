use std::sync::atomic::AtomicBool;

use grep_regex::RegexMatcher;

use crate::services::grep::FoundLine;

pub(in crate::services::grep) struct Collector<'a> {
    pub(in crate::services::grep) matcher: &'a RegexMatcher,
    pub(in crate::services::grep) max_line_chars: usize,
    pub(in crate::services::grep) cancel: &'a AtomicBool,
    pub(in crate::services::grep) lines: Vec<FoundLine>,
    /// A NUL byte was found: the file is binary, and anything found in it is discarded.
    pub(in crate::services::grep) binary: bool,
}
