use std::collections::HashMap;
use std::path::Path;

use flux_dap::Breakpoint;

use crate::debug::model::breakpoint_rows::BreakpointRow;
use crate::debug::model::breakpoint_texts::{in_line, sign};
use crate::debug::model::debugger::Debugger;

/// All breakpoints, by file and line.
pub(in crate::debug) fn rows(debugger: &Debugger) -> Vec<BreakpointRow> {
    let all = debugger.breakpoints().all();
    let folders = folders(all);
    all.iter()
        .map(|breakpoint| BreakpointRow {
            id: breakpoint.id,
            path: breakpoint.path.clone(),
            line: breakpoint.line,
            enabled: breakpoint.enabled,
            sign: sign(breakpoint, debugger.answer(breakpoint.id)),
            place: format!("{}:{}", name(&breakpoint.path), breakpoint.line + 1).into(),
            folder: folders
                .get(breakpoint.path.as_path())
                .cloned()
                .unwrap_or_default()
                .into(),
            text: in_line(breakpoint).into(),
        })
        .collect()
}

pub(in crate::debug) fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The folders of the files whose name isn't theirs alone: as many of the last ones as tell them
/// apart.
fn folders(breakpoints: &[Breakpoint]) -> HashMap<&Path, String> {
    let mut named: HashMap<String, Vec<&Path>> = HashMap::new();
    for breakpoint in breakpoints {
        let files = named.entry(name(&breakpoint.path)).or_default();
        if files.last() != Some(&breakpoint.path.as_path()) {
            files.push(&breakpoint.path);
        }
    }
    let mut folders = HashMap::new();
    for files in named.into_values().filter(|files| files.len() > 1) {
        let deepest = files.iter().map(|path| parts(path).len()).max();
        let deepest = deepest.unwrap_or_default();
        for path in &files {
            let others = || files.iter().filter(|other| *other != path);
            let count = (1..deepest)
                .find(|&count| others().all(|other| last(other, count) != last(path, count)))
                .unwrap_or(deepest);
            folders.insert(*path, last(path, count));
        }
    }
    folders
}

fn parts(path: &Path) -> Vec<String> {
    let folder = path.parent().unwrap_or(path);
    folder
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect()
}

/// The last `count` folders of a file.
fn last(path: &Path, count: usize) -> String {
    let parts = parts(path);
    parts[parts.len().saturating_sub(count)..].join("/")
}

#[cfg(test)]
mod tests {
    use flux_dap::BreakpointStore;

    use super::*;

    #[test]
    fn files_of_one_name_are_told_apart_by_their_folders() {
        let mut store = BreakpointStore::default();
        for path in [
            "/p/api/orders/main.py",
            "/p/web/orders/main.py",
            "/p/jobs/main.py",
            "/p/only.py",
        ] {
            store.set(Path::new(path), 1);
            store.set(Path::new(path), 5);
        }
        let folders = folders(store.all());
        let folder = |path: &str| folders.get(Path::new(path)).map(String::as_str);
        assert_eq!(folder("/p/api/orders/main.py"), Some("api/orders"));
        assert_eq!(folder("/p/web/orders/main.py"), Some("web/orders"));
        assert_eq!(folder("/p/jobs/main.py"), Some("jobs"));
        assert_eq!(folder("/p/only.py"), None);
    }

    #[test]
    fn rows_go_by_file_and_line() {
        let mut debugger = Debugger::default();
        let store = debugger.breakpoints_mut();
        store.set(Path::new("/p/b.py"), 3);
        store.set(Path::new("/p/a.py"), 41);
        store.set(Path::new("/p/a.py"), 2);
        let places: Vec<_> = rows(&debugger).into_iter().map(|row| row.place).collect();
        assert_eq!(places, ["a.py:3", "a.py:42", "b.py:4"]);
    }
}
