//! A conflicted file on disk.

use std::io::Read;
use std::path::Path;

/// How much of a file tells a binary one, as git itself looks.
const PROBE: u64 = 8000;

/// Whether the file at `path` is binary; one that can't be read isn't said to be.
pub(crate) fn is_binary_file(path: &Path) -> bool {
    let mut start = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(PROBE).read_to_end(&mut start));
    read.is_ok() && flux_git::is_binary(&start)
}
