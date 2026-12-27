use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{App, Context, KeyBinding, Window, actions};

use crate::base::picker::Picker;
use crate::search::model::file_finder::BoardSearch;
use crate::search::recent_files;
use crate::search::ui::file_finder::{FileFinder, ProjectFiles};
use crate::workspace::Workspace;

actions!(file_finder, [Toggle]);

/// The recent files an empty query offers.
const RECENT_LIMIT: usize = 6;

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(cx, [KeyBinding::new("cmd-p", Toggle, Some("Workspace"))]);
}

pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let boards = workspace.saved_board_summaries(cx);
    let place = workspace.root().map(|root| {
        (
            root.to_owned(),
            recent_paths(workspace, root, cx),
            open_paths(workspace, root, cx),
            workspace.git().clone(),
        )
    });
    let weak = cx.entity().downgrade();
    workspace.toggle_modal(window, cx, move |window, cx| {
        let project =
            place.map(|(root, recent, open, git)| ProjectFiles::new(root, recent, open, git, cx));
        let finder = FileFinder {
            project,
            boards: BoardSearch::new(boards),
            workspace: weak,
            query: Default::default(),
        };
        Picker::new(finder, window, cx)
    });
}

/// The files in tabs, by their paths inside the project.
fn open_paths(workspace: &Workspace, root: &Path, cx: &App) -> HashSet<PathBuf> {
    workspace
        .editors(cx)
        .iter()
        .filter_map(|editor| editor.read(cx).document().path()?.strip_prefix(root).ok())
        .map(Path::to_path_buf)
        .collect()
}

/// What an empty query offers first: the files looked at lately, then the other open ones (after a
/// restart nothing was looked at yet) — without the one in front and those that are gone.
fn recent_paths(workspace: &Workspace, root: &Path, cx: &App) -> Vec<PathBuf> {
    let active = workspace.active_path(cx);
    let open = workspace.editors(cx);
    let open = open
        .iter()
        .filter_map(|editor| editor.read(cx).document().path()?.strip_prefix(root).ok())
        .map(Path::to_path_buf);
    let mut seen = HashSet::new();
    recent_files::recent(root, cx)
        .into_iter()
        .chain(open)
        .filter(|path| seen.insert(path.clone()))
        .filter(|path| {
            let path = root.join(path);
            active.as_ref() != Some(&path) && path.is_file()
        })
        .take(RECENT_LIMIT)
        .collect()
}
