#[cfg(doc)]
use crate::model::output::ServerLog;

/// [`ServerLog::last_error`] over the stderr lines, oldest first: the first error of the last block
/// of cargo's output (the cause comes first, "failed searching for potential workspace" after it),
/// with its place and the block's hint, if any. A block starts after a line of the server's own
/// log (a timestamp) or its "stderr:" heading; rust-analyzer's last log line may carry the cause
/// itself ("… `cargo metadata` exited with an error: error: unclosed array…").
pub(in crate::model::output) fn last_error_in(lines: &[&str]) -> Option<String> {
    const INLINE: &str = "error: ";
    let is_error = |line: &str| {
        let line = line.trim_start();
        line.starts_with("error:") || line.starts_with("error[")
    };
    let starts_block = |line: &str| {
        let line = line.trim_start();
        line == "stderr:"
            || line
                .get(..4)
                .is_some_and(|year| year.parse::<u16>().is_ok())
    };
    let last = lines.iter().rposition(|line| is_error(line))?;
    // The block of the last error: its first line, and the log line that heads it.
    let mut start = 0;
    let mut first = last;
    for index in (0..last).rev() {
        if starts_block(lines[index]) {
            start = index + 1;
            break;
        }
        if is_error(lines[index]) {
            first = index;
        }
    }
    let end = lines[last..]
        .iter()
        .position(|line| starts_block(line))
        .map_or(lines.len(), |offset| last + offset);
    let inline = start
        .checked_sub(1)
        .map(|heading| lines[heading])
        .and_then(|heading| {
            heading
                .rfind(INLINE)
                .map(|at| &heading[at + INLINE.len()..])
        });
    let (message, after) = match inline {
        Some(message) => (message.trim(), start),
        None => {
            let line = lines[first].trim();
            let message = line.split_once(": ").map_or(line, |(_, message)| message);
            (message.trim(), first + 1)
        }
    };
    if message.is_empty() {
        return None;
    }
    let location = lines
        .get(after)
        .and_then(|next| next.trim_start().strip_prefix("-->"))
        .map(str::trim)
        .filter(|location| !location.is_empty());
    let mut text = match location {
        Some(location) => format!("{message} ({location})"),
        None => message.to_string(),
    };
    let help = lines[start..end]
        .iter()
        .find_map(|line| line.trim_start().strip_prefix("help:"))
        .map(str::trim)
        .filter(|help| !help.is_empty());
    if let Some(help) = help {
        text.push('\n');
        let mut chars = help.chars();
        if let Some(first) = chars.next() {
            text.extend(first.to_uppercase());
            text.push_str(chars.as_str());
        }
    }
    Some(text)
}
