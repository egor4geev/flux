//! Recent projects: directories, most recent first. Stored between launches in the file
//! `~/Library/Application Support/flux/recent-projects` (one path per line).
//!
//! The file path can be overridden with `FLUX_RECENT_FILE`. In verification scenarios
//! (`FLUX_SCENARIO`), without it the list is neither read nor written: agent runs don't end up in
//! the author's list. I/O errors don't interfere with operation: the list simply won't be saved (a
//! message goes to stderr).
//!
//! What the start page knows about them besides — pinned or not, when last opened — is in the file
//! `recent-marks` beside it: `<seconds since 1970, 0 — unknown>\t<1 — pinned>\t<path>` per line.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many projects to remember.
pub const MAX_RECENT: usize = 10;

/// Recent projects, most recent first; directories that have disappeared are skipped.
pub fn load() -> Vec<PathBuf> {
    store_path().map_or_else(Vec::new, |file| load_from(&file))
}

/// Remembers the project as the first in the list; returns the new list (directories that have
/// disappeared are skipped in it but remain in the file: the volume may simply not be connected).
pub fn record(root: &Path) -> Vec<PathBuf> {
    match store_path() {
        Some(file) => record_in(&file, root),
        None => vec![root.to_path_buf()],
    }
}

/// The list as the file has it now (another window may have added a project since this one read
/// it); `None` when there is no file to read (a scenario without `FLUX_RECENT_FILE`).
pub fn stored() -> Option<Vec<PathBuf>> {
    store_path().map(|file| load_from(&file))
}

/// Forgets a project ("Remove from Recent Projects" of the project popup, part 10.4); returns the
/// new list, as [`record`] does.
pub fn remove(root: &Path) -> Vec<PathBuf> {
    match store_path() {
        Some(file) => remove_in(&file, root),
        None => Vec::new(),
    }
}

/// Every project of the list for the start page, folders that have disappeared included: the pinned
/// ones first (they stay even when the list has long forgotten them), each part the most recent
/// first; whether it is pinned and when it was last opened.
pub fn listed() -> Vec<(PathBuf, bool, Option<SystemTime>)> {
    store_path().map_or_else(Vec::new, |file| listed_in(&file))
}

/// Pins a project to the top of the start page's list, or lets it go.
pub fn set_pinned(root: &Path, pinned: bool) {
    if let Some(file) = store_path() {
        change_mark(&file, root, |mark| mark.1 = pinned);
    }
}

/// Whether projects are reported to macOS as recent documents ([`gpui::App::add_recent_document`]:
/// the Dock menu's recent folders, even while Flux isn't running). Never from a scenario or a test:
/// those would end up in the author's own list.
pub fn tells_the_system() -> bool {
    !cfg!(test) && std::env::var_os("FLUX_SCENARIO").is_none()
}

/// Reports the list to macOS, oldest first so the most recent ends up on top (once at launch: the
/// projects opened before Flux started reporting them).
pub fn tell_the_system(cx: &gpui::App) {
    if tells_the_system() {
        for root in load().iter().rev() {
            cx.add_recent_document(root);
        }
    }
}

fn store_path() -> Option<PathBuf> {
    store_path_for(
        std::env::var_os("FLUX_RECENT_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Where the list is stored: an explicit file, otherwise (outside a scenario) Application Support.
fn store_path_for(
    recent_file: Option<OsString>,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(file) = recent_file.filter(|file| !file.is_empty()) {
        return Some(file.into());
    }
    if scenario {
        return None;
    }
    let home = PathBuf::from(home?);
    Some(flux_platform::paths::support_dir_in(&home).join("recent-projects"))
}

fn load_from(file: &Path) -> Vec<PathBuf> {
    read(file).into_iter().filter(|dir| dir.is_dir()).collect()
}

/// A project's opening time (seconds since 1970, 0 — unknown), whether it is pinned, its folder.
type Mark = (u64, bool, PathBuf);

fn marks_path(file: &Path) -> PathBuf {
    file.with_file_name("recent-marks")
}

fn parse_marks(text: &str) -> Vec<Mark> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.trim_end_matches('\r').splitn(3, '\t');
            let opened = parts.next()?.parse().ok()?;
            let pinned = parts.next()? == "1";
            let path = PathBuf::from(parts.next()?);
            path.is_absolute().then_some((opened, pinned, path))
        })
        .collect()
}

fn read_marks(file: &Path) -> Vec<Mark> {
    // No file yet, or one that can't be read: nothing is pinned.
    fs::read_to_string(marks_path(file)).map_or_else(|_| Vec::new(), |text| parse_marks(&text))
}

/// Changes a project's mark (a new one — never opened, not pinned) and writes the file; marks of
/// projects that are neither pinned nor in the list go.
fn change_mark(file: &Path, root: &Path, change: impl FnOnce(&mut Mark)) {
    let mut marks = read_marks(file);
    let same = |mark: &Mark| flux_platform::same_path(&mark.2, root);
    let at = marks.iter().position(same).unwrap_or_else(|| {
        marks.push((0, false, root.to_path_buf()));
        marks.len() - 1
    });
    change(&mut marks[at]);
    let list = read(file);
    marks.retain(|(_, pinned, path)| {
        *pinned
            || flux_platform::same_path(path, root)
            || list
                .iter()
                .any(|known| flux_platform::same_path(known, path))
    });
    let text: String = marks
        .iter()
        .filter_map(|(opened, pinned, path)| Some((opened, pinned, path.to_str()?)))
        .filter(|(_, _, path)| !path.contains(['\n', '\r']))
        .map(|(opened, pinned, path)| format!("{opened}\t{}\t{path}\n", u8::from(*pinned)))
        .collect();
    let marks = marks_path(file);
    if let Err(error) = write_text(&marks, &text) {
        eprintln!("flux: {}: {error}", marks.display());
    }
}

fn listed_in(file: &Path) -> Vec<(PathBuf, bool, Option<SystemTime>)> {
    let marks = read_marks(file);
    let mark_of = |path: &Path| {
        marks
            .iter()
            .find(|(_, _, known)| flux_platform::same_path(known, path))
    };
    let list = read(file);
    let forgotten: Vec<PathBuf> = marks
        .iter()
        .filter(|(_, pinned, _)| *pinned)
        .map(|(_, _, path)| path.clone())
        .filter(|path| {
            !list
                .iter()
                .any(|known| flux_platform::same_path(known, path))
        })
        .collect();
    let mut projects: Vec<_> = list
        .into_iter()
        .chain(forgotten)
        .map(|path| {
            let mark = mark_of(&path);
            let opened = mark
                .map(|mark| mark.0)
                .filter(|seconds| *seconds > 0)
                .and_then(|seconds| UNIX_EPOCH.checked_add(Duration::from_secs(seconds)));
            (path, mark.is_some_and(|mark| mark.1), opened)
        })
        .collect();
    // Stable: each part keeps its order.
    projects.sort_by_key(|(_, pinned, _)| !pinned);
    projects
}

fn record_in(file: &Path, root: &Path) -> Vec<PathBuf> {
    let list = push_front(read(file), root);
    if let Err(error) = write(file, &list) {
        eprintln!("flux: {}: {error}", file.display());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    change_mark(file, root, |mark| mark.0 = now);
    list.into_iter()
        .filter(|dir| flux_platform::same_path(dir, root) || dir.is_dir())
        .collect()
}

fn remove_in(file: &Path, root: &Path) -> Vec<PathBuf> {
    let mut list = read(file);
    let before = list.len();
    list.retain(|known| !flux_platform::same_path(known, root));
    if list.len() != before
        && let Err(error) = write(file, &list)
    {
        eprintln!("flux: {}: {error}", file.display());
    }
    list.into_iter().filter(|dir| dir.is_dir()).collect()
}

fn read(file: &Path) -> Vec<PathBuf> {
    match fs::read_to_string(file) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            eprintln!("flux: {}: {error}", file.display());
            Vec::new()
        }
    }
}

/// File → list: one path per line; empty lines, relative paths, and duplicates are skipped, and
/// anything beyond [`MAX_RECENT`] is dropped.
fn parse(text: &str) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = Vec::new();
    for line in text.lines() {
        let path = Path::new(line.trim_end_matches('\r'));
        if path.is_absolute()
            && !list
                .iter()
                .any(|known| flux_platform::same_path(known, path))
        {
            list.push(path.to_path_buf());
        }
    }
    list.truncate(MAX_RECENT);
    list
}

/// `root` goes first; its previous place is freed; the length is at most [`MAX_RECENT`].
fn push_front(mut list: Vec<PathBuf>, root: &Path) -> Vec<PathBuf> {
    list.retain(|known| !flux_platform::same_path(known, root));
    list.insert(0, root.to_path_buf());
    list.truncate(MAX_RECENT);
    list
}

/// List → file text. Paths that can't be written as a line (non-UTF-8, containing a line break) are
/// skipped; otherwise reading would produce a different path.
fn serialize(list: &[PathBuf]) -> String {
    list.iter()
        .filter_map(|path| path.to_str())
        .filter(|path| !path.contains(['\n', '\r']))
        .map(|path| format!("{path}\n"))
        .collect()
}

fn write(file: &Path, list: &[PathBuf]) -> io::Result<()> {
    write_text(file, &serialize(list))
}

/// Writes through a temporary file next to the target and a `rename`: the file is never left
/// half-written. The temporary file's name includes the process ID: two flux windows don't write to
/// the same temporary file.
fn write_text(file: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut temp = file.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    fs::write(&temp, text)?;
    fs::rename(&temp, file).inspect_err(|_| {
        fs::remove_file(&temp).ok();
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    /// Each test has its own temporary directory: tests run in parallel.
    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("flux-recent-test-{}-{name}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A full path of the system: `/a/one`, on Windows `C:\a\one`.
    fn full(path: &str) -> String {
        if cfg!(windows) {
            format!("C:{}", path.replace('/', "\\"))
        } else {
            path.to_string()
        }
    }

    #[test]
    fn parse_skips_blanks_relative_paths_and_repeats() {
        let (one, three) = (full("/a/one"), full("/b/three"));
        let text = format!("{one}\n\nrelative/two\n{one}\r\n{three}\n");
        assert_eq!(parse(&text), paths(&[&one, &three]));
        let many: String = (0..MAX_RECENT + 5)
            .map(|n| full(&format!("/p/{n}")) + "\n")
            .collect();
        assert_eq!(parse(&many).len(), MAX_RECENT);
    }

    #[test]
    fn recorded_project_moves_to_the_front() {
        let list = paths(&["/a", "/b", "/c"]);
        assert_eq!(
            push_front(list.clone(), Path::new("/c")),
            paths(&["/c", "/a", "/b"])
        );
        assert_eq!(
            push_front(list, Path::new("/new")),
            paths(&["/new", "/a", "/b", "/c"])
        );
        let full: Vec<PathBuf> = (0..MAX_RECENT).map(|n| format!("/p/{n}").into()).collect();
        let list = push_front(full, Path::new("/newest"));
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!(list[0], Path::new("/newest"));
        assert_eq!(
            list.last().unwrap(),
            Path::new(&format!("/p/{}", MAX_RECENT - 2))
        );
    }

    #[test]
    fn unwritable_paths_are_left_out() {
        let list = paths(&["/a", "/with\nnewline", "/b"]);
        assert_eq!(serialize(&list), "/a\n/b\n");
    }

    #[test]
    fn store_path_honours_override_and_scenarios() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            store_path_for(None, false, home.clone()),
            Some(crate::base::settings::support_file(
                "/Users/me",
                "recent-projects"
            ))
        );
        assert_eq!(store_path_for(None, true, home.clone()), None);
        assert_eq!(
            store_path_for(Some("/tmp/r".into()), true, home.clone()),
            Some(PathBuf::from("/tmp/r"))
        );
        assert_eq!(
            store_path_for(Some(OsString::new()), false, home),
            Some(crate::base::settings::support_file(
                "/Users/me",
                "recent-projects"
            ))
        );
        assert_eq!(store_path_for(None, false, None), None);
    }

    #[test]
    fn record_writes_the_file_and_load_reads_existing_dirs() {
        let dir = temp_dir("roundtrip");
        let (one, two) = (dir.join("one"), dir.join("two"));
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        // The storage directory is created on the first write.
        let file = dir.join("store/recent-projects");

        assert_eq!(record_in(&file, &one), vec![one.clone()]);
        assert_eq!(record_in(&file, &two), vec![two.clone(), one.clone()]);
        assert_eq!(record_in(&file, &one), vec![one.clone(), two.clone()]);
        assert_eq!(load_from(&file), vec![one.clone(), two.clone()]);

        // A directory that has disappeared is not shown but stays in the file.
        fs::remove_dir_all(&two).unwrap();
        assert_eq!(load_from(&file), vec![one.clone()]);
        assert_eq!(read(&file), vec![one.clone(), two.clone()]);
        // No temporary files are left.
        let leftovers = fs::read_dir(dir.join("store")).unwrap().count();
        assert_eq!(leftovers, 2, "the list and the marks");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn removed_project_leaves_the_file() {
        let dir = temp_dir("remove");
        let (one, two, gone) = (dir.join("one"), dir.join("two"), dir.join("gone"));
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        let file = dir.join("recent-projects");
        record_in(&file, &gone);
        record_in(&file, &two);
        record_in(&file, &one);

        // The rest keeps its order; a directory that has disappeared stays in the file.
        assert_eq!(remove_in(&file, &two), vec![one.clone()]);
        assert_eq!(read(&file), vec![one.clone(), gone.clone()]);
        // A project that isn't in the list changes nothing.
        assert_eq!(remove_in(&file, &dir.join("other")), vec![one.clone()]);
        assert_eq!(read(&file), vec![one.clone(), gone]);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pinned_projects_go_first_and_outlive_the_list() {
        let dir = temp_dir("pins");
        let file = dir.join("recent-projects");
        let roots: Vec<PathBuf> = (0..3).map(|n| dir.join(format!("p{n}"))).collect();
        for root in &roots {
            fs::create_dir_all(root).unwrap();
            record_in(&file, root);
        }
        let shown = || -> Vec<(PathBuf, bool)> {
            listed_in(&file)
                .into_iter()
                .map(|(path, pinned, _)| (path, pinned))
                .collect()
        };
        let (a, b, c) = (roots[0].clone(), roots[1].clone(), roots[2].clone());
        change_mark(&file, &a, |mark| mark.1 = true);
        assert_eq!(
            shown(),
            [(a.clone(), true), (c.clone(), false), (b.clone(), false)]
        );
        // Opened, a project knows when; the time survives pinning.
        assert!(
            listed_in(&file)
                .iter()
                .all(|(_, _, opened)| opened.is_some())
        );

        // Out of the list, a pinned project stays; one that isn't goes with its mark.
        remove_in(&file, &a);
        remove_in(&file, &b);
        assert_eq!(shown(), [(a.clone(), true), (c.clone(), false)]);
        change_mark(&file, &a, |mark| mark.1 = false);
        assert_eq!(shown(), [(c.clone(), false)]);
        assert_eq!(read_marks(&file).len(), 2);

        // A folder that has disappeared is still listed, for the user to forget it.
        fs::remove_dir_all(&c).unwrap();
        assert_eq!(shown(), [(c, false)]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn broken_marks_are_skipped() {
        let path = full("/a/one");
        let text = format!("12\t1\t{path}\nx\t1\t/b\n5\t0\n0\t0\trelative\n");
        assert_eq!(parse_marks(&text), [(12, true, PathBuf::from(path))]);
    }

    #[test]
    fn missing_file_is_an_empty_list() {
        let dir = temp_dir("missing");
        assert!(load_from(&dir.join("nothing")).is_empty());
        fs::remove_dir_all(&dir).ok();
    }
}
