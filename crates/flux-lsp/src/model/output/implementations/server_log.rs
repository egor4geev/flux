use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use crate::model::output::{Line, LogSource, ServerLog, last_error_in};

/// How many lines a log keeps; older ones go.
const MAX_LINES: usize = 5000;

/// A longer line is cut: a server may print a whole JSON document on one line.
const MAX_LINE_CHARS: usize = 2000;

impl Default for ServerLog {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerLog {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            lines: Mutex::new(VecDeque::new()),
        }
    }

    fn lines(&self) -> MutexGuard<'_, VecDeque<Line>> {
        self.lines.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adds `text`; several lines become several entries.
    pub fn push(&self, source: LogSource, text: &str) {
        let at = self.started.elapsed();
        let mut lines = self.lines();
        for line in text.lines() {
            let line = line.trim_end();
            let text = match line.char_indices().nth(MAX_LINE_CHARS) {
                Some((end, _)) => format!("{}…", &line[..end]),
                None => line.to_string(),
            };
            if lines.len() == MAX_LINES {
                lines.pop_front();
            }
            lines.push_back(Line { at, source, text });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines().is_empty()
    }

    /// The log as text, oldest first: `[  12.345] stderr  …`.
    pub fn text(&self) -> String {
        let lines = self.lines();
        let mut text = String::with_capacity(lines.iter().map(|line| line.text.len() + 20).sum());
        for line in lines.iter() {
            let _ = writeln!(
                text,
                "[{:8.3}] {:<7} {}",
                line.at.as_secs_f64(),
                line.source.label(),
                line.text
            );
        }
        text
    }

    /// The last error the server printed on stderr in the form of cargo and rustc ("error: …",
    /// then " --> file:line:column"): "unclosed table, expected `]` (Cargo.toml:5:14)". What
    /// rust-analyzer couldn't load a project over is only there — its status just says "Failed
    /// to load workspaces.".
    pub fn last_error(&self) -> Option<String> {
        let lines = self.lines();
        let stderr: Vec<&str> = lines
            .iter()
            .filter(|line| line.source == LogSource::Stderr)
            .map(|line| line.text.as_str())
            .collect();
        last_error_in(&stderr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::MessageType;

    #[test]
    fn lines_are_kept_with_their_source_and_the_oldest_go() {
        let log = ServerLog::new();
        assert!(log.is_empty());
        log.push(LogSource::Flux, "started");
        log.push(LogSource::Stderr, "one\ntwo  ");
        log.push(LogSource::Message(MessageType::WARNING), "careful");
        let text = log.text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].ends_with("] flux    started"), "{text}");
        assert!(lines[2].ends_with("] stderr  two"), "{text}");
        assert!(lines[3].ends_with("] warning careful"), "{text}");

        for i in 0..MAX_LINES + 10 {
            log.push(LogSource::Stderr, &i.to_string());
        }
        let text = log.text();
        assert_eq!(text.lines().count(), MAX_LINES);
        assert!(
            text.lines()
                .last()
                .unwrap()
                .ends_with(&(MAX_LINES + 9).to_string())
        );
        assert!(!text.contains("started"));
    }

    #[test]
    fn long_lines_are_cut() {
        let log = ServerLog::new();
        log.push(LogSource::Stderr, &"я".repeat(MAX_LINE_CHARS + 5));
        let text = log.text();
        assert!(text.trim_end().ends_with('…'));
        assert_eq!(text.chars().filter(|c| *c == 'я').count(), MAX_LINE_CHARS);
    }

    #[test]
    fn the_first_cargo_error_of_the_last_block_with_its_place_and_hint() {
        // What rust-analyzer prints when a Cargo.toml above the project is broken (twice).
        let block = [
            "stderr:",
            "error: unclosed array, expected `]`",
            " --> ../Cargo.toml:7:46",
            "  |",
            "7 | serde = { version = \"1\", features = [\"derive\"",
            "error: failed searching for potential workspace",
            "help: to avoid searching for a non-existent workspace, add `[workspace]`",
            "",
        ];
        let mut stderr =
            vec!["2026-10-15T10:26:53.43294+03:00 ERROR failed fetching cargo workspace"];
        stderr.extend(block);
        stderr.push("2026-10-15T10:26:53.487895+03:00  WARN failed to run `cargo metadata`");
        stderr.extend(block);
        assert_eq!(
            last_error_in(&stderr).as_deref(),
            Some(
                "unclosed array, expected `]` (../Cargo.toml:7:46)\nTo avoid searching for a \
                 non-existent workspace, add `[workspace]`"
            )
        );
        // rust-analyzer's own error last: the cause is at the end of its line.
        let mut ra = stderr.clone();
        ra.extend([
            "2026-10-15T10:43:57.711534+03:00 ERROR FetchWorkspaceError: rust-analyzer failed to \
             load workspace: Failed to run `cargo metadata`: `cargo metadata` exited with an \
             error: error: unclosed array, expected `]`",
            " --> ../Cargo.toml:7:46",
            "  |",
            "error: failed searching for potential workspace",
            "help: to avoid searching for a non-existent workspace, add `[workspace]`",
        ]);
        assert_eq!(
            last_error_in(&ra).as_deref(),
            Some(
                "unclosed array, expected `]` (../Cargo.toml:7:46)\nTo avoid searching for a \
                 non-existent workspace, add `[workspace]`"
            )
        );
        // A broken Cargo.toml of the project itself: no hint.
        let own = [
            "2026-10-15T10:28:00.970968+03:00 ERROR failed fetching cargo workspace root",
            "stderr:",
            "error: unclosed table, expected `]`",
            " --> Cargo.toml:5:14",
            "  |",
            "5 | [dependencies",
        ];
        assert_eq!(
            last_error_in(&own).as_deref(),
            Some("unclosed table, expected `]` (Cargo.toml:5:14)")
        );
        assert_eq!(last_error_in(&["all good", "ERROR in a log line"]), None);
        assert_eq!(
            last_error_in(&["error[E0433]: failed to resolve"]).as_deref(),
            Some("failed to resolve")
        );
    }

    #[test]
    fn only_stderr_counts_for_the_last_error() {
        let log = ServerLog::new();
        log.push(LogSource::Stderr, "error: broken\n --> Cargo.toml:1:1");
        log.push(
            LogSource::Message(MessageType::ERROR),
            "error: from a message",
        );
        assert_eq!(log.last_error().as_deref(), Some("broken (Cargo.toml:1:1)"));
    }
}
