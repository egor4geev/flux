//! Background project search, file discovery, name matching and preview reads.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use flux_core::Document;
use flux_search::{
    FileMask, FileMatches, GrepOptions, GrepSummary, QueryError, SearchQuery, match_file_names,
    search_project, walk_files,
};
use futures::channel::mpsc::UnboundedSender;
use gpui::SharedString;

use crate::i18n::trf;
use crate::search::model::project_search::{FileHit, NAMED_FILES_EXPANDED};

/// Searches in the background and sends each matching file to the results list.
pub(in crate::search) fn run_search(
    root: PathBuf,
    query: SearchQuery,
    files: Option<FileMask>,
    cancel: Arc<AtomicBool>,
    sender: UnboundedSender<FileMatches>,
) -> Result<GrepSummary, QueryError> {
    let options = GrepOptions {
        files,
        ..Default::default()
    };
    search_project(&root, &query, &options, &cancel, |file| {
        sender.unbounded_send(file).ok();
    })
}

/// Collects relative file paths during the background walk.
pub(in crate::search) fn project_paths(root: PathBuf, cancel: Arc<AtomicBool>) -> Vec<Arc<str>> {
    let paths = Mutex::new(Vec::new());
    walk_files(&root, &cancel, |path| {
        let path: Arc<str> = path.to_string_lossy().into();
        paths.lock().unwrap_or_else(|e| e.into_inner()).push(path);
    });
    paths.into_inner().unwrap_or_else(|e| e.into_inner())
}

/// Matches names in the background and pairs the hits with their paths.
pub(in crate::search) fn match_names(
    query: String,
    files: Option<FileMask>,
    paths: Arc<Vec<Arc<str>>>,
) -> (Vec<FileHit>, usize) {
    let paths = match files {
        Some(mask) => {
            let fits = |path: &&Arc<str>| mask.fits(Path::new(&***path));
            Arc::new(paths.iter().filter(fits).cloned().collect())
        }
        None => paths,
    };
    let (found, total) = match_file_names(&query, &paths, NAMED_FILES_EXPANDED);
    let hits: Vec<FileHit> = found
        .into_iter()
        .map(|found| FileHit {
            path: paths[found.index].clone(),
            positions: found.positions,
        })
        .collect();
    (hits, total)
}

/// Larger files are not shown in the preview: reading and parsing them would take a noticeable
/// amount of time.
const MAX_PREVIEW_BYTES: u64 = 2 * 1024 * 1024;

/// Reads a file for the preview (on a background thread); a file that is too large yields a message
/// instead of text.
pub(in crate::search) fn read_preview(path: &Path) -> Result<Document, SharedString> {
    let size = std::fs::metadata(path)
        .map_err(|err| SharedString::from(err.to_string()))?
        .len();
    if size > MAX_PREVIEW_BYTES {
        let megabytes = size as f64 / (1024. * 1024.);
        return Err(trf(
            "{0} MB — too large to preview",
            &[&format!("{megabytes:.1}")],
        )
        .into());
    }
    Document::open(path).map_err(|err| err.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::channel::mpsc;
    use std::fs;

    #[test]
    fn name_hits_keep_the_matched_path_and_its_character_positions() {
        let paths = Arc::new(vec!["other.rs".into(), "src/main.rs".into()]);
        let (hits, total) = match_names("main".into(), None, paths.clone());
        let toml = FileMask::parse("*.toml").unwrap();
        assert_eq!(match_names("main".into(), toml, paths).1, 0);
        assert_eq!((hits.len(), total), (1, 1));
        assert_eq!(&*hits[0].path, "src/main.rs");
        assert_eq!(hits[0].positions, [4, 5, 6, 7]);
    }

    #[test]
    fn the_walk_search_stream_and_preview_agree_on_the_file() {
        let root = std::env::temp_dir().join(format!("flux-project-search-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("sample.rs");
        fs::write(&path, "needle needle").unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let paths = project_paths(root.clone(), cancel.clone());
        let (sender, mut receiver) = mpsc::unbounded();
        let query = SearchQuery {
            text: "needle".into(),
            ..Default::default()
        };
        let summary = run_search(root.clone(), query, None, cancel, sender).unwrap();
        let preview = read_preview(&path).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();

        assert_eq!(paths, [Arc::<str>::from("sample.rs")]);
        assert_eq!((summary.matches, summary.files_matched), (2, 1));
        let file = receiver.try_recv().unwrap();
        assert_eq!(file.path, Path::new("sample.rs"));
        assert_eq!(file.lines[0].ranges, [0..6, 7..13]);
        assert_eq!(receiver.try_recv().unwrap_err(), mpsc::TryRecvError::Closed);
        assert_eq!(preview.text(), "needle needle");
    }
}
