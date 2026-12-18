//! A request's code: its title and its mention.

use std::path::Path;

use crate::agents;
use crate::agents::model::fix_request::Code;

impl Code {
    /// "main.rs:12–20": the file's name and lines, for the session's title.
    pub(in crate::agents::model::fix_request) fn short(&self) -> String {
        let name = Path::new(&self.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.clone());
        match self.lines {
            None => name,
            Some((first, last)) if first == last => format!("{name}:{first}"),
            Some((first, last)) => format!("{name}:{first}–{last}"),
        }
    }

    pub(in crate::agents::model::fix_request) fn mention(&self) -> String {
        agents::mention(&self.path, self.lines)
    }
}
