use std::path::{Path, PathBuf};

use crate::api::{Breakpoint, BreakpointDetails, BreakpointId};
use crate::model::breakpoints::BreakpointStore;

impl BreakpointStore {
    /// As they were saved; their ids are new.
    pub fn restore(saved: Vec<Breakpoint>, muted: bool) -> Self {
        let mut store = Self {
            muted,
            ..Self::default()
        };
        for breakpoint in saved {
            let id = store.set(&breakpoint.path, breakpoint.line);
            store.enable(id, breakpoint.enabled);
            store.describe(id, breakpoint.details);
        }
        store
    }

    /// All of them, by file and line.
    pub fn all(&self) -> &[Breakpoint] {
        &self.items
    }

    /// Those of a file, by line.
    pub fn in_file(&self, path: &Path) -> impl Iterator<Item = &Breakpoint> {
        self.items
            .iter()
            .filter(move |breakpoint| breakpoint.path == path)
    }

    pub fn get(&self, id: BreakpointId) -> Option<&Breakpoint> {
        self.items.iter().find(|breakpoint| breakpoint.id == id)
    }

    pub fn at(&self, path: &Path, line: usize) -> Option<&Breakpoint> {
        self.in_file(path)
            .find(|breakpoint| breakpoint.line == line)
    }

    /// Those a session stops at.
    pub fn active(&self) -> Vec<Breakpoint> {
        let on = |breakpoint: &&Breakpoint| breakpoint.enabled && !self.muted;
        self.items.iter().filter(on).cloned().collect()
    }

    /// A click in the gutter: sets a breakpoint on the line, or takes away the one there. The new
    /// one's id.
    pub fn toggle(&mut self, path: &Path, line: usize) -> Option<BreakpointId> {
        match self.at(path, line).map(|breakpoint| breakpoint.id) {
            Some(id) => {
                self.remove(id);
                None
            }
            None => Some(self.set(path, line)),
        }
    }

    /// The breakpoint of the line: the one there, or a new one.
    pub fn set(&mut self, path: &Path, line: usize) -> BreakpointId {
        if let Some(breakpoint) = self.at(path, line) {
            return breakpoint.id;
        }
        self.last_id += 1;
        let id = BreakpointId(self.last_id);
        self.items.push(Breakpoint {
            id,
            path: path.to_path_buf(),
            line,
            enabled: true,
            details: BreakpointDetails::default(),
        });
        self.sort();
        id
    }

    /// `true` — it was there.
    pub fn remove(&mut self, id: BreakpointId) -> bool {
        self.keep(|breakpoint| breakpoint.id != id)
    }

    pub fn clear(&mut self) -> bool {
        self.keep(|_| false)
    }

    /// `true` — it was the other way.
    pub fn enable(&mut self, id: BreakpointId, enabled: bool) -> bool {
        self.change(id, |breakpoint| breakpoint.enabled = enabled)
    }

    /// Its condition, passes and message from now on; those without a letter are none.
    pub fn describe(&mut self, id: BreakpointId, details: BreakpointDetails) -> bool {
        self.change(id, |breakpoint| breakpoint.details = details.tidy())
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// `true` — it was the other way.
    pub fn mute(&mut self, muted: bool) -> bool {
        std::mem::replace(&mut self.muted, muted) != muted
    }

    /// Where the edits of the file have moved its breakpoints: `lines` has all that are left, one
    /// whose line is gone isn't among them. Of two that met on a line the upper one stays.
    pub fn follow(&mut self, path: &Path, lines: &[(BreakpointId, usize)]) -> bool {
        let before: Vec<_> = self.places(path);
        self.items.retain_mut(|breakpoint| {
            if breakpoint.path != path {
                return true;
            }
            let line = lines.iter().find(|(id, _)| *id == breakpoint.id);
            if let Some((_, line)) = line {
                breakpoint.line = *line;
            }
            line.is_some()
        });
        self.sort();
        self.items
            .dedup_by(|lower, upper| lower.path == upper.path && lower.line == upper.line);
        self.places(path) != before
    }

    /// A file or a folder has another name now.
    pub fn renamed(&mut self, from: &Path, to: &Path) -> bool {
        let mut changed = false;
        for breakpoint in &mut self.items {
            if let Ok(rest) = breakpoint.path.strip_prefix(from) {
                breakpoint.path = match rest.as_os_str().is_empty() {
                    true => to.to_path_buf(),
                    false => to.join(rest),
                };
                changed = true;
            }
        }
        self.sort();
        self.items
            .dedup_by(|second, first| second.path == first.path && second.line == first.line);
        changed
    }

    /// Files and folders that are no more.
    pub fn deleted(&mut self, paths: &[PathBuf]) -> bool {
        self.keep(|breakpoint| !paths.iter().any(|path| breakpoint.path.starts_with(path)))
    }

    fn places(&self, path: &Path) -> Vec<(BreakpointId, usize)> {
        self.in_file(path)
            .map(|breakpoint| (breakpoint.id, breakpoint.line))
            .collect()
    }

    fn keep(&mut self, stays: impl Fn(&Breakpoint) -> bool) -> bool {
        let before = self.items.len();
        self.items.retain(stays);
        self.items.len() != before
    }

    fn change(&mut self, id: BreakpointId, how: impl FnOnce(&mut Breakpoint)) -> bool {
        let Some(breakpoint) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let before = breakpoint.clone();
        how(breakpoint);
        *breakpoint != before
    }

    /// Among those of one line the order stays.
    fn sort(&mut self) {
        self.items
            .sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::BreakpointKind;

    fn lines(store: &BreakpointStore, path: &str) -> Vec<usize> {
        store
            .in_file(Path::new(path))
            .map(|breakpoint| breakpoint.line)
            .collect()
    }

    #[test]
    fn a_click_sets_and_takes_away() {
        let mut store = BreakpointStore::default();
        let file = Path::new("/p/a.py");
        let second = store.toggle(file, 9).unwrap();
        let first = store.toggle(file, 4).unwrap();
        assert_ne!(first, second);
        assert_eq!(lines(&store, "/p/a.py"), [4, 9]);
        assert_eq!(store.toggle(file, 9), None);
        assert_eq!(lines(&store, "/p/a.py"), [4]);
        // The line has one already: it is that one.
        assert_eq!(store.set(file, 4), first);
        assert!(store.remove(first) && !store.remove(first));
    }

    #[test]
    fn a_session_gets_those_that_are_on() {
        let mut store = BreakpointStore::default();
        let on = store.set(Path::new("/p/a.py"), 1);
        let off = store.set(Path::new("/p/a.py"), 2);
        assert!(store.enable(off, false));
        assert!(!store.enable(off, false), "it was off");
        let active: Vec<_> = store.active().into_iter().map(|item| item.id).collect();
        assert_eq!(active, [on]);
        assert!(store.mute(true));
        assert!(store.active().is_empty());
        assert!(store.is_muted() && !store.mute(true));
    }

    #[test]
    fn what_is_written_makes_the_kind() {
        let mut store = BreakpointStore::default();
        let id = store.set(Path::new("/p/a.py"), 1);
        let kind = |store: &BreakpointStore| store.get(id).unwrap().kind();
        assert_eq!(kind(&store), BreakpointKind::Plain);
        let mut details = BreakpointDetails {
            condition: Some(" total > 3 ".into()),
            hits: Some("  ".into()),
            message: None,
        };
        assert!(store.describe(id, details.clone()));
        assert_eq!(kind(&store), BreakpointKind::Conditional);
        let written = &store.get(id).unwrap().details;
        assert_eq!(written.condition.as_deref(), Some("total > 3"));
        assert_eq!(written.hits, None);
        details.message = Some("total = {total}".into());
        store.describe(id, details);
        assert_eq!(kind(&store), BreakpointKind::Logpoint);
    }

    #[test]
    fn edits_move_them_and_a_deleted_line_takes_its_own() {
        let mut store = BreakpointStore::default();
        let file = Path::new("/p/a.py");
        let (a, b, c) = (store.set(file, 1), store.set(file, 5), store.set(file, 8));
        let other = store.set(Path::new("/p/b.py"), 1);
        assert!(
            !store.follow(file, &[(a, 1), (b, 5), (c, 8)]),
            "as they were"
        );
        // Two lines above, the line of `b` is gone.
        assert!(store.follow(file, &[(a, 3), (c, 9)]));
        assert_eq!(lines(&store, "/p/a.py"), [3, 9]);
        assert!(store.get(other).is_some());
        // The lines between them are gone: they meet.
        assert!(store.follow(file, &[(a, 3), (c, 3)]));
        assert_eq!(lines(&store, "/p/a.py"), [3]);
        assert!(store.get(a).is_some());
    }

    #[test]
    fn they_go_with_their_files() {
        let mut store = BreakpointStore::default();
        store.set(Path::new("/p/src/a.py"), 1);
        store.set(Path::new("/p/src/b.py"), 2);
        store.set(Path::new("/p/srcs/c.py"), 3);
        assert!(store.renamed(Path::new("/p/src"), Path::new("/p/lib")));
        assert_eq!(lines(&store, "/p/lib/a.py"), [1]);
        assert_eq!(lines(&store, "/p/srcs/c.py"), [3]);
        assert!(store.renamed(Path::new("/p/lib/a.py"), Path::new("/p/lib/z.py")));
        assert_eq!(lines(&store, "/p/lib/z.py"), [1]);
        assert!(store.deleted(&[PathBuf::from("/p/lib")]));
        assert_eq!(store.all().len(), 1);
        assert!(!store.deleted(&[PathBuf::from("/p/lib")]));
    }

    #[test]
    fn saved_ones_come_back_as_they_were() {
        let mut store = BreakpointStore::default();
        let id = store.set(Path::new("/p/a.py"), 7);
        store.enable(id, false);
        store.describe(
            id,
            BreakpointDetails {
                hits: Some("% 3".into()),
                ..Default::default()
            },
        );
        store.mute(true);
        let saved = store.all().to_vec();
        let again = BreakpointStore::restore(saved.clone(), store.is_muted());
        let one = &again.all()[0];
        assert_eq!((one.line, one.enabled), (7, false));
        assert_eq!(one.details, saved[0].details);
        assert!(again.is_muted());
    }
}
