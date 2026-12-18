use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::base::markdown;
use crate::i18n::{tr, trf};

/// The longest answer to one question its row shows alone; a longer one also opens in the details.
const ANSWER_IN_ROW: usize = 40;

/// The row of a thought: "Thinking…" while it streams; then how long it took — or just
/// "Thought" when that is unknown (it came whole: a saved conversation, a subagent) or under a
/// second (no "0 s" or milliseconds).
pub(in crate::agents::ui::transcript) fn thinking_label(
    streaming: bool,
    tokens: u64,
    duration: Option<Duration>,
) -> String {
    if streaming {
        return if tokens > 0 {
            trf("Thinking… {0} tokens", &[&format_tokens(tokens)])
        } else {
            tr("Thinking…").to_string()
        };
    }
    match duration.filter(|duration| duration.as_secs() > 0) {
        Some(duration) => trf("Thought for {0}", &[&format_duration(duration)]),
        None => tr("Thought").to_string(),
    }
}

/// A live clock, as the CLI's: whole seconds from "0 s" ("0 s", "12 s", "1 min 5 s") — no
/// milliseconds flickering through the first second.
pub(crate) fn format_elapsed(elapsed: Duration) -> String {
    match elapsed.as_secs() {
        0 => trf("{0} s", &[&0]),
        _ => format_duration(elapsed),
    }
}

/// "350 ms", "12 s", "1 min 5 s", "1 h 2 min": how long something finished took.
pub(crate) fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    if seconds == 0 {
        return trf("{0} ms", &[&duration.as_millis()]);
    }
    if seconds < 60 {
        return trf("{0} s", &[&seconds]);
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        let rest = seconds % 60;
        if rest == 0 {
            return trf("{0} min", &[&minutes]);
        }
        return trf("{0} min {1} s", &[&minutes, &rest]);
    }
    trf("{0} h {1} min", &[&(minutes / 60), &(minutes % 60)])
}

/// "950", "1.2k", "35k", "1.2M".
pub(crate) fn format_tokens(tokens: u64) -> String {
    match tokens {
        0..1_000 => tokens.to_string(),
        1_000..10_000 => format!("{:.1}k", tokens as f64 / 1_000.),
        10_000..1_000_000 => format!("{}k", tokens / 1_000),
        _ => format!("{:.1}M", tokens as f64 / 1_000_000.),
    }
}

/// A path relative to the project root when it is inside it.
pub(crate) fn relative(path: &Path, root: &Path) -> String {
    let path: PathBuf = path.into();
    match path.strip_prefix(root) {
        Ok(relative) if !relative.as_os_str().is_empty() => relative.to_string_lossy().into_owned(),
        _ => path.to_string_lossy().into_owned(),
    }
}

/// At most `max` lines, and how many were left out.
pub(crate) fn clip_lines(text: &str, max: usize) -> (&str, usize) {
    let total = text.lines().count();
    if total <= max {
        return (text, 0);
    }
    let end = text
        .match_indices('\n')
        .nth(max - 1)
        .map_or(text.len(), |(index, _)| index);
    (&text[..end], total - max)
}

pub(in crate::agents::ui::transcript) fn clip_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((index, _)) => format!("{}…", text[..index].trim_end()),
        None => text.to_string(),
    }
}

/// Markdown as plain text: the text of its spans, without the markers (`**kiwi**` → `kiwi`).
pub(in crate::agents::ui::transcript) fn plain_text(markdown: &str) -> String {
    markdown::parse_inline(markdown)
        .into_iter()
        .map(|span| span.text)
        .collect()
}

/// Whether an answer to Claude's question reads whole in its row ([`ANSWER_IN_ROW`]).
pub(in crate::agents::ui::transcript) fn fits_in_row(answer: &str) -> bool {
    answer.chars().count() <= ANSWER_IN_ROW && !answer.contains('\n')
}

/// The first `count` lines, joined (an answer in short).
pub(in crate::agents::ui::transcript) fn first_lines(text: &str, count: usize) -> String {
    text.trim()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(count)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first non-blank line of `text`, with " …" when more lines follow.
pub(crate) fn first_line(text: &str) -> String {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let line = lines.next().unwrap_or("");
    if lines.next().is_some() {
        format!("{line} …")
    } else {
        line.to_string()
    }
}

pub(in crate::agents::ui::transcript) fn compact_json(value: &Value, max: usize) -> String {
    if value.is_null() {
        return String::new();
    }
    clip_chars(&value.to_string(), max)
}

/// "https://docs.rs/gpui/latest" → "docs.rs".
pub(in crate::agents::ui::transcript) fn host(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_tokens_read_short() {
        assert_eq!(format_duration(Duration::from_millis(350)), "350 ms");
        assert_eq!(format_duration(Duration::from_secs(12)), "12 s");
        assert_eq!(format_duration(Duration::from_secs(65)), "1 min 5 s");
        assert_eq!(format_duration(Duration::from_secs(120)), "2 min");
        assert_eq!(format_duration(Duration::from_secs(3720)), "1 h 2 min");
        assert_eq!(format_tokens(950), "950");
        assert_eq!(format_tokens(1_234), "1.2k");
        assert_eq!(format_tokens(35_400), "35k");
        assert_eq!(format_tokens(1_250_000), "1.2M");
    }

    #[test]
    fn live_clocks_count_whole_seconds_from_zero() {
        assert_eq!(format_elapsed(Duration::ZERO), "0 s");
        assert_eq!(format_elapsed(Duration::from_millis(350)), "0 s");
        assert_eq!(format_elapsed(Duration::from_millis(1_999)), "1 s");
        assert_eq!(format_elapsed(Duration::from_secs(65)), "1 min 5 s");
    }

    #[test]
    fn a_thought_shows_its_time_only_when_it_is_known() {
        assert_eq!(thinking_label(true, 0, None), "Thinking…");
        assert_eq!(thinking_label(true, 1_234, None), "Thinking… 1.2k tokens");
        assert_eq!(
            thinking_label(false, 0, Some(Duration::from_millis(6_002))),
            "Thought for 6 s"
        );
        // Came whole (a saved conversation), or under a second: no "0 s", no milliseconds.
        assert_eq!(thinking_label(false, 0, None), "Thought");
        assert_eq!(
            thinking_label(false, 0, Some(Duration::from_millis(2))),
            "Thought"
        );
    }

    #[test]
    fn a_script_names_its_first_statement_on_one_line() {
        assert_eq!(
            first_line("\nls\ncat counter.txt\ngit status --short\n"),
            "ls …"
        );
        assert_eq!(first_line("  git status --short  "), "git status --short");
        assert_eq!(first_line(""), "");
    }

    #[test]
    fn long_output_is_clipped_by_lines() {
        let text = "1\n2\n3\n4\n5";
        assert_eq!(clip_lines(text, 3), ("1\n2\n3", 2));
        assert_eq!(clip_lines(text, 5), (text, 0));
        assert_eq!(clip_chars("abcdef", 3), "abc…");
        assert_eq!(host("https://docs.rs/gpui/latest"), "docs.rs");
    }

    #[test]
    fn a_long_answer_opens_in_the_details() {
        assert!(fits_in_row("Option B"));
        assert!(fits_in_row(&"a".repeat(ANSWER_IN_ROW)));
        assert!(!fits_in_row(&"a".repeat(ANSWER_IN_ROW + 1)));
        assert!(!fits_in_row("two\nlines"));
    }
}
