//! The project's interface: searching the project the plugin may read.

use std::sync::Mutex;
use std::time::Instant;

use crate::api::bindings::flux::plugin::project;
use crate::runtime::State;

impl project::Host for State {
    fn root(&mut self) -> Option<String> {
        self.host
            .root
            .as_ref()
            .map(|root| root.to_string_lossy().into_owned())
    }

    fn search(
        &mut self,
        query: project::Query,
        max_matches: u32,
    ) -> Result<project::SearchResult, String> {
        self.host.require_project()?;
        let started = Instant::now();
        let result = self.search_project(query, max_matches);
        self.host.waited += started.elapsed();
        result
    }
}

impl State {
    fn search_project(
        &mut self,
        query: project::Query,
        max_matches: u32,
    ) -> Result<project::SearchResult, String> {
        let host = &self.host;
        let root = host
            .root
            .clone()
            .ok_or_else(|| "The window has no project".to_string())?;
        let query = flux_search::SearchQuery {
            text: query.text,
            case_sensitive: query.case_sensitive,
            whole_word: query.whole_word,
            regex: query.regex,
        };
        let mut options = flux_search::GrepOptions::default();
        if max_matches > 0 {
            options.max_matches = max_matches as usize;
        }
        let found = Mutex::new(Vec::new());
        let summary = flux_search::search_project(&root, &query, &options, &host.cancel, |file| {
            found.lock().unwrap().push(file)
        })
        .map_err(|err| err.message)?;
        let mut files = found.into_inner().unwrap();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let files = files
            .into_iter()
            .map(|file| project::FileMatches {
                // With `/` on every system: the same plugin runs on all of them.
                path: file
                    .path
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
                lines: file
                    .lines
                    .into_iter()
                    .map(|line| project::LineMatch {
                        line: line.line as u32,
                        text: line.text,
                        column_offset: line.column_offset as u32,
                        ranges: line
                            .ranges
                            .into_iter()
                            .map(|range| (range.start as u32, range.end as u32))
                            .collect(),
                    })
                    .collect(),
            })
            .collect();
        Ok(project::SearchResult {
            files,
            truncated: summary.truncated,
        })
    }
}
