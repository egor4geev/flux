use std::fmt;

use crate::model::query::QueryError;

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for QueryError {}

impl From<grep_regex::Error> for QueryError {
    /// regex-syntax parse errors are multi-line: the pattern, a `^` pointer and an `error: …` line.
    /// For the status we keep only the gist.
    fn from(err: grep_regex::Error) -> Self {
        let text = err.to_string();
        let reason = text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("error:"))
            .next_back()
            .map(str::trim);
        let message = match reason {
            Some(reason) => format!("regex parse error: {reason}"),
            None => text
                .lines()
                .next()
                .unwrap_or("invalid query")
                .trim()
                .to_string(),
        };
        Self { message }
    }
}
