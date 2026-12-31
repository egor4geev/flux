use crate::services::install::{Finished, last_line};

impl Finished {
    pub(in crate::services::install) fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// `Err` with the program's last words when it failed.
    pub(in crate::services::install) fn check(self, what: &str) -> Result<Self, String> {
        if self.status.success() {
            return Ok(self);
        }
        // What went wrong is said to stderr, by a few programs only to stdout.
        let said = [&self.stderr, &self.stdout]
            .map(|stream| last_line(&String::from_utf8_lossy(stream)))
            .into_iter()
            .find(|line| !line.is_empty());
        Err(match said {
            Some(message) => format!("{what} failed: {message}"),
            None => format!("{what} failed ({})", self.status),
        })
    }
}
