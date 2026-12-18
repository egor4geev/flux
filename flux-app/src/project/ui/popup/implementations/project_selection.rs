use std::path::{Path, PathBuf};

use gpui::{App, Window};

use crate::base::theme::Theme;
use crate::project::ui::popup::{Project, Row};
use crate::workspace::Workspace;

/// How many recent projects besides the current one the popup offers.
pub const MAX_OTHERS: usize = 5;

// --- The list ---

/// The projects the popup shows: the current one first (even when the recent list doesn't have
/// it — a scenario without the list's file), then up to [`MAX_OTHERS`] other recent projects
/// whose folders `exist`, most recent first.
fn rows(
    recent: &[PathBuf],
    current: Option<&Path>,
    open_elsewhere: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
) -> Vec<Row> {
    let current_row = current.map(|path| Row {
        path: path.to_path_buf(),
        current: true,
        open_elsewhere: false,
    });
    let others = recent
        .iter()
        .filter(|path| Some(path.as_path()) != current && exists(path))
        .take(MAX_OTHERS)
        .map(|path| Row {
            path: path.clone(),
            current: false,
            open_elsewhere: open_elsewhere.contains(path),
        });
    current_row.into_iter().chain(others).collect()
}

/// The popup's projects for the window `workspace` is in: the recent list as the file has it now.
pub(in crate::project::ui::popup) fn projects_of(
    workspace: &mut Workspace,
    window: &Window,
    cx: &mut App,
) -> Vec<Project> {
    let ui = Theme::ui(cx);
    let current = workspace.root().map(Path::to_path_buf);
    let elsewhere = open_roots(window, cx);
    let recent = workspace.recent_projects();
    rows(recent, current.as_deref(), &elsewhere, Path::is_dir)
        .into_iter()
        .map(|row| Project::new(row, &ui))
        .collect()
}

/// The projects of the other Flux windows.
fn open_roots(window: &Window, cx: &App) -> Vec<PathBuf> {
    let this = window.window_handle().window_id();
    cx.windows()
        .into_iter()
        .filter(|handle| handle.window_id() != this)
        .filter_map(|handle| handle.downcast::<Workspace>())
        .filter_map(|handle| Some(handle.read(cx).ok()?.root()?.to_path_buf()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    fn shown(rows: &[Row]) -> Vec<(&str, bool, bool)> {
        rows.iter()
            .map(|row| (row.path.to_str().unwrap(), row.current, row.open_elsewhere))
            .collect()
    }

    #[test]
    fn the_current_project_comes_first_then_five_others() {
        let recent = paths(&["/p/a", "/p/b", "/p/c", "/p/d", "/p/e", "/p/f", "/p/g"]);
        let rows = rows(&recent, Some(Path::new("/p/c")), &[], |_| true);
        assert_eq!(
            shown(&rows),
            [
                ("/p/c", true, false),
                ("/p/a", false, false),
                ("/p/b", false, false),
                ("/p/d", false, false),
                ("/p/e", false, false),
                ("/p/f", false, false),
            ]
        );
    }

    #[test]
    fn missing_folders_are_skipped_and_others_marked() {
        let recent = paths(&["/p/a", "/gone", "/p/b", "/p/c"]);
        let open = paths(&["/p/b"]);
        let rows = rows(&recent, None, &open, |path| !path.starts_with("/gone"));
        assert_eq!(
            shown(&rows),
            [
                ("/p/a", false, false),
                ("/p/b", false, true),
                ("/p/c", false, false),
            ]
        );
    }

    #[test]
    fn a_current_project_missing_from_the_list_is_still_shown() {
        let rows = rows(&[], Some(Path::new("/p/new")), &[], |_| true);
        assert_eq!(shown(&rows), [("/p/new", true, false)]);
        assert!(super::rows(&[], None, &[], |_| true).is_empty());
    }
}
