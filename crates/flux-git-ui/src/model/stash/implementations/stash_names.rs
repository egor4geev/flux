//! A stash's name, label, place and title, the sides of its files' diffs.

use flux_git::{FileChange, FileStatus, Stash};

use crate::model::commit::details::ListedFile;
use flux_base::i18n::{tr, trf};
use flux_editor::diff_view::DiffSide;

/// `stash@{2}`.
pub(crate) fn stash_name(stash: &Stash) -> String {
    format!("stash@{{{}}}", stash.index)
}

/// "stash@{1}: Parser experiment". Built without a template: the name's braces would read as one
/// of its placeholders.
pub(crate) fn stash_label(stash: &Stash) -> String {
    format!("{}: {}", stash_name(stash), stash_title(stash))
}

/// "stash@{1} · on main".
pub(crate) fn stash_place(stash: &Stash) -> String {
    match &stash.branch {
        Some(branch) => format!("{} · {}", stash_name(stash), trf("on {0}", &[branch])),
        None => stash_name(stash),
    }
}

/// The message a row shows: the user's own, or git's "WIP on main: …"; never empty.
pub(crate) fn stash_title(stash: &Stash) -> String {
    let message = stash.message.trim();
    if message.is_empty() {
        stash_name(stash)
    } else {
        message.to_string()
    }
}

/// The files of a stash for a list, by their paths.
pub(crate) fn stashed_files(stash: &Stash, mut files: Vec<FileChange>) -> Vec<ListedFile> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
        .into_iter()
        .map(|change| {
            let (left, right) = diff_sides(stash, &change);
            ListedFile {
                change,
                left,
                right,
            }
        })
        .collect()
}

/// The two sides of a stashed file's diff: the commit the stash was made on (a renamed file — at
/// its old path), and the stash (an untracked file is in the stash's third parent).
pub(crate) fn diff_sides(stash: &Stash, file: &FileChange) -> (DiffSide, DiffSide) {
    let untracked = file.status == FileStatus::Untracked;
    let left = DiffSide::Revision {
        rev: flux_git::stash::stash_base(&stash.oid),
        path: file.orig_path.clone().unwrap_or_else(|| file.path.clone()),
        label: tr("Before the stash").to_string(),
    };
    let right = DiffSide::Revision {
        rev: if untracked {
            flux_git::stash::untracked_commit(&stash.oid)
        } else {
            stash.oid.clone()
        },
        path: file.path.clone(),
        label: trf("Stash · {0}", &[&stash_title(stash)]),
    };
    (left, right)
}
