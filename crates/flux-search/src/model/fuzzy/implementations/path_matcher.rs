use std::sync::Arc;

use nucleo::pattern::{CaseMatching, Normalization};
use nucleo::{Config, Matcher, Nucleo};

use crate::model::fuzzy::{Haystack, PathInjector, PathMatch, PathMatcher, char_positions};

impl PathMatcher {
    /// `notify` is called from nucleo's worker threads when it is time to call
    /// [`tick`](Self::tick): new paths have appeared or matches have been computed. By itself it is
    /// not rate-limited, so redraws should be throttled.
    pub fn new(notify: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            nucleo: Nucleo::new(Config::DEFAULT.match_paths(), notify, None, 1),
            matcher: Matcher::new(Config::DEFAULT.match_paths()),
            query: String::new(),
            running: false,
        }
    }

    pub fn injector(&self) -> PathInjector {
        PathInjector {
            injector: self.nucleo.injector(),
        }
    }

    /// Sets a new query; matching starts on the nearest [`tick`](Self::tick). If the query was only
    /// appended to, nucleo goes through just the previous matches.
    pub fn set_query(&mut self, query: &str) {
        if query == self.query {
            return;
        }
        // An appended query does not widen the result set, except when the old one ended with an
        // escape (`\`) or an end anchor (`$`): then the meaning of the last word changes. nucleo
        // checks negation (`!word`) itself.
        let append = query.starts_with(&self.query)
            && !self.query.ends_with('\\')
            && !self.query.ends_with('$');
        self.nucleo
            .pattern
            .reparse(0, query, CaseMatching::Smart, Normalization::Smart, append);
        self.query = query.to_string();
    }

    /// Collects the ready results without waiting for the threads. `true` means the list of matches
    /// changed.
    pub fn tick(&mut self) -> bool {
        let status = self.nucleo.tick(0);
        self.running = status.running;
        status.changed
    }

    /// Not everything is ready yet (as of the last [`tick`](Self::tick)): matching is in progress
    /// or someone holds a [`PathInjector`], so the walk continues.
    pub fn is_running(&self) -> bool {
        self.running || self.nucleo.active_injectors() > 0
    }

    /// The total number of paths (as of the last [`tick`](Self::tick)).
    pub fn item_count(&self) -> usize {
        self.nucleo.snapshot().item_count() as usize
    }

    /// The number of paths that match the query (as of the last [`tick`](Self::tick)).
    pub fn match_count(&self) -> usize {
        self.nucleo.snapshot().matched_item_count() as usize
    }

    /// The `n`-th match in descending score order (for an empty query, in insertion order) with the
    /// positions of the matched characters. The positions are computed here, so only the visible
    /// rows should be requested.
    pub fn get(&mut self, n: usize) -> Option<PathMatch> {
        let snapshot = self.nucleo.snapshot();
        let item = snapshot.get_matched_item(u32::try_from(n).ok()?)?;
        let mut indices = Vec::new();
        snapshot.pattern().column_pattern(0).indices(
            item.matcher_columns[0].slice(..),
            &mut self.matcher,
            &mut indices,
        );
        let path = item.data.clone();
        let positions = char_positions(&path, &mut indices, Haystack::String);
        Some(PathMatch { path, positions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    /// Waits for matching and feeding to finish.
    fn settle(matcher: &mut PathMatcher) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            matcher.tick();
            if !matcher.is_running() {
                return;
            }
            assert!(Instant::now() < deadline, "PathMatcher never settled");
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn paths(matcher: &mut PathMatcher) -> Vec<String> {
        (0..matcher.match_count())
            .map(|n| matcher.get(n).unwrap().path.to_string())
            .collect()
    }

    #[test]
    fn path_matcher_fills_from_threads_and_settles() {
        let notified = Arc::new(AtomicUsize::new(0));
        let counter = notified.clone();
        let mut matcher = PathMatcher::new(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
        let injector = matcher.injector();
        let workers: Vec<_> = (0..4)
            .map(|t| {
                let injector = injector.clone();
                thread::spawn(move || {
                    for i in 0..2_500 {
                        injector.push(Path::new(&format!("dir{t}/file{i}.rs")));
                    }
                })
            })
            .collect();
        drop(injector);
        assert!(matcher.is_running(), "injectors are still alive");
        for worker in workers {
            worker.join().unwrap();
        }
        settle(&mut matcher);
        assert_eq!(matcher.item_count(), 10_000);
        assert_eq!(matcher.match_count(), 10_000, "empty query matches all");
        assert!(notified.load(Ordering::Relaxed) > 0);

        matcher.set_query("dir3/file2499");
        settle(&mut matcher);
        assert_eq!(matcher.get(0).unwrap().path.as_ref(), "dir3/file2499.rs");
        assert!(matcher.get(matcher.match_count()).is_none());
    }

    #[test]
    fn path_matcher_ranks_and_reports_char_positions() {
        let mut matcher = PathMatcher::new(Arc::new(|| {}));
        let injector = matcher.injector();
        for path in [
            "crates/flux-app/src/editor.rs",
            "crates/flux-app/src/element.rs",
            "docs/заметки/редактор.md",
            "README.md",
        ] {
            injector.push(Path::new(path));
        }
        drop(injector);
        settle(&mut matcher);
        assert_eq!(
            paths(&mut matcher),
            [
                "crates/flux-app/src/editor.rs",
                "crates/flux-app/src/element.rs",
                "docs/заметки/редактор.md",
                "README.md",
            ],
            "empty query keeps insertion order"
        );

        matcher.set_query("edrs");
        settle(&mut matcher);
        let first = matcher.get(0).unwrap();
        assert_eq!(first.path.as_ref(), "crates/flux-app/src/editor.rs");
        assert_eq!(first.positions.len(), 4);

        matcher.set_query("ed");
        settle(&mut matcher);
        let mut found = paths(&mut matcher);
        found.sort();
        assert_eq!(found, ["README.md", "crates/flux-app/src/editor.rs"]);
        // The query was appended to: nucleo goes through only the previous matches.
        matcher.set_query("edit");
        settle(&mut matcher);
        assert_eq!(paths(&mut matcher), ["crates/flux-app/src/editor.rs"]);
        // The query got shorter: wider again.
        matcher.set_query("e");
        settle(&mut matcher);
        assert_eq!(matcher.match_count(), 3);
        // `$` is the exact end of the path, not a fuzzy one.
        matcher.set_query("md$");
        settle(&mut matcher);
        assert_eq!(matcher.match_count(), 2);

        // Cyrillic in a path: the positions are character indices, not grapheme or byte indices.
        matcher.set_query("редmd");
        settle(&mut matcher);
        let found = matcher.get(0).unwrap();
        assert_eq!(found.path.as_ref(), "docs/заметки/редактор.md");
        let chars: Vec<char> = found.path.chars().collect();
        let picked: String = found.positions.iter().map(|&i| chars[i]).collect();
        assert_eq!(picked, "редmd");
    }

    #[test]
    fn negated_append_rescores() {
        let mut matcher = PathMatcher::new(Arc::new(|| {}));
        let injector = matcher.injector();
        for path in ["a.rs", "ab.rs", "abc.rs"] {
            injector.push(Path::new(path));
        }
        drop(injector);
        matcher.set_query("!ab");
        settle(&mut matcher);
        assert_eq!(paths(&mut matcher), ["a.rs"]);
        // "!abc" excludes fewer than "!ab": the appended query widened the result set.
        matcher.set_query("!abc");
        settle(&mut matcher);
        let mut found = paths(&mut matcher);
        found.sort();
        assert_eq!(found, ["a.rs", "ab.rs"]);
    }
}
