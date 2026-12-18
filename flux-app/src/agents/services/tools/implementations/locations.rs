use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_core::Rope;
use flux_core::text::{CharClass, char_class, line_start};
use flux_lsp::{LanguageServer, lsp_types};
use futures::channel::oneshot;
use gpui::{App, AsyncApp, Context, Entity, Task};
use serde_json::Value;

use crate::editor::Editor;
use crate::editor::lsp::{FileServers, LspStore};
use crate::editor::navigation::canonical;
use crate::workspace::Workspace;

/// How long a tool waits for a file's language server: to start, to open the file, to report.
const SERVER_WAIT: Duration = Duration::from_secs(5);

/// How often a tool looks whether the server is there yet.
const POLL: Duration = Duration::from_millis(100);

/// A line of code in an answer is cut to this many characters.
pub(in crate::agents::services::tools) const MAX_CODE_CHARS: usize = 160;

// --- Paths and positions ---

/// The file a tool names: relative to the project root or absolute; it must exist.
pub(in crate::agents::services::tools) fn resolve_path(
    root: Option<&Path>,
    input: &Value,
) -> Result<PathBuf, String> {
    let Some(given) = input["path"]
        .as_str()
        .filter(|path| !path.trim().is_empty())
    else {
        return Err("`path` is required.".into());
    };
    let path = Path::new(given.trim());
    let path = match root {
        Some(root) if path.is_relative() => root.join(path),
        _ => path.to_path_buf(),
    };
    if path.is_dir() {
        return Err(format!("{given} is a folder, not a file."));
    }
    if !path.is_file() {
        return Err(format!("There is no file {given}."));
    }
    Ok(normalized(&path))
}

/// `a/./b/../c` → `a/c`, without touching the disk (symlinks stay as the user sees them).
pub(in crate::agents::services::tools) fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// A path for the model: relative to the root inside the project, else absolute.
pub(in crate::agents::services::tools) fn shown(path: &Path, root: Option<&Path>) -> String {
    root.and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// 1-based line and column of a character index.
pub(in crate::agents::services::tools) fn line_col(text: &Rope, pos: usize) -> (usize, usize) {
    let pos = pos.min(text.len_chars());
    let line = text.char_to_line(pos);
    (line + 1, pos - line_start(text, line) + 1)
}

/// The character index of `line` (1-based) and `column` or `symbol` on it.
pub(in crate::agents::services::tools) fn resolve_position(
    text: &Rope,
    input: &Value,
) -> Result<usize, String> {
    let lines = text.len_lines();
    let Some(line) = input["line"].as_u64().map(|line| line as usize) else {
        return Err("`line` is required (1-based).".into());
    };
    if line == 0 || line > lines {
        return Err(format!(
            "Line {line} is out of range: the file has {lines} lines."
        ));
    }
    let start = line_start(text, line - 1);
    let content: String = text
        .line(line - 1)
        .chars()
        .take_while(|c| *c != '\n' && *c != '\r')
        .collect();
    if let Some(column) = input["column"].as_u64().map(|column| column as usize) {
        let length = content.chars().count();
        if column == 0 || column > length + 1 {
            return Err(format!(
                "Column {column} is out of range: line {line} has {length} characters."
            ));
        }
        return Ok(start + column - 1);
    }
    let Some(symbol) = input["symbol"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Err("Give `symbol` (the name on that line) or `column`.".into());
    };
    match find_symbol(&content, symbol) {
        Some(column) => Ok(start + column),
        None => Err(format!(
            "`{symbol}` is not on line {line}: `{}`",
            cut(content.trim(), MAX_CODE_CHARS)
        )),
    }
}

/// Where `symbol` is on a line, as a whole word (its last part for `a::b`, `a.b`): the character
/// index of that part.
fn find_symbol(line: &str, symbol: &str) -> Option<usize> {
    let chars: Vec<char> = line.chars().collect();
    let wanted: Vec<char> = symbol.chars().collect();
    // The last identifier of a path: `std::fs::read` → `read`.
    let last = symbol
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |at| symbol[..=at].chars().count());
    let is_word = |c: char| char_class(c) == CharClass::Word;
    (0..chars.len())
        .filter(|&at| chars[at..].starts_with(&wanted))
        .find(|&at| {
            let before = at.checked_sub(1).map(|i| chars[i]);
            let after = chars.get(at + wanted.len()).copied();
            !before.is_some_and(is_word) && !after.is_some_and(is_word)
        })
        .map(|at| at + last)
}

/// Text for one line of an answer: at most `max` characters.
pub(in crate::agents::services::tools) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max - 1).collect();
    format!("{kept}…")
}

/// The text of an open document (with its unsaved changes), by canonical path.
pub(in crate::agents::services::tools) fn open_texts(
    workspace: &Workspace,
    cx: &App,
) -> HashMap<PathBuf, Rope> {
    workspace
        .editors(cx)
        .into_iter()
        .filter_map(|editor| {
            let editor = editor.read(cx);
            Some((
                canonical(editor.document.path()?),
                editor.document.text().clone(),
            ))
        })
        .collect()
}

pub(in crate::agents::services::tools) fn editor_for(
    workspace: &Workspace,
    path: &Path,
    cx: &App,
) -> Option<Entity<Editor>> {
    let key = canonical(path);
    workspace
        .editors(cx)
        .into_iter()
        .find(|editor| editor.read(cx).document.path().map(canonical) == Some(key.clone()))
}

/// Waits for `receiver` at most `timeout`: `true` — it came.
pub(in crate::agents::services::tools) async fn wait(
    receiver: oneshot::Receiver<()>,
    timeout: Duration,
    cx: &mut AsyncApp,
) -> bool {
    let timer = cx.background_executor().timer(timeout);
    matches!(
        futures::future::select(receiver, timer).await,
        futures::future::Either::Left((Ok(()), _))
    )
}

/// Why a file's server can't answer, for the model.
pub(in crate::agents::services::tools) fn server_problem(
    lsp: &LspStore,
    path: &Path,
    shown_path: &str,
) -> String {
    match lsp.file_waiting(path) {
        Some(FileServers::Starting(name)) => {
            format!("{name} is still starting for {shown_path}; try again in a moment.")
        }
        Some(FileServers::Missing(name)) => {
            format!("{name} is not installed, so Flux can't answer.")
        }
        Some(FileServers::Failed(name, reason)) => format!("{name} stopped: {reason}"),
        None if !lsp.serves(path) => {
            format!("Flux has no language server for {shown_path}.")
        }
        None => format!("The language server hasn't opened {shown_path} yet; try again."),
    }
}

/// The main server of `path` with the file open on it: an open editor's, or the file opened in the
/// background, waiting up to [`SERVER_WAIT`] for the server to start.
/// A file's main server and the file's URI on it, or why there is none.
type FileServer = Result<(LanguageServer, lsp_types::Uri), String>;

pub(in crate::agents::services::tools) fn file_server(
    workspace: &mut Workspace,
    path: &Path,
    cx: &mut Context<Workspace>,
) -> Result<Task<FileServer>, String> {
    let lsp = workspace.lsp.clone();
    let root = workspace.root().map(Path::to_path_buf);
    let shown_path = shown(path, root.as_deref());
    if !lsp.read(cx).serves(path) {
        return Err(format!("Flux has no language server for {shown_path}."));
    }
    if let Some(found) = lsp.read(cx).file_server(path, cx) {
        return Ok(Task::ready(Ok(found)));
    }
    if editor_for(workspace, path, cx).is_none()
        && !lsp.update(cx, |lsp, cx| lsp.open_background(path, cx))
    {
        return Err(format!(
            "Flux can't open {shown_path} on its language server (too big?)."
        ));
    }
    let path = path.to_path_buf();
    Ok(cx.spawn(async move |_, cx| {
        let started = std::time::Instant::now();
        loop {
            let found = lsp.read_with(cx, |lsp, cx| lsp.file_server(&path, cx));
            match found {
                Ok(Some(found)) => return Ok(found),
                Ok(None) => {}
                Err(_) => return Err("The window is closing.".to_string()),
            }
            let gave_up = lsp
                .read_with(cx, |lsp, _| {
                    matches!(
                        lsp.file_waiting(&path),
                        Some(FileServers::Missing(_) | FileServers::Failed(..))
                    )
                })
                .unwrap_or(true);
            if gave_up || started.elapsed() > SERVER_WAIT {
                return Err(lsp
                    .read_with(cx, |lsp, _| server_problem(lsp, &path, &shown_path))
                    .unwrap_or_default());
            }
            cx.background_executor().timer(POLL).await;
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::services::tools::format_places;
    use crate::editor::locations::NavTarget;
    use serde_json::json;

    fn rope(text: &str) -> Rope {
        Rope::from_str(text)
    }

    #[test]
    fn positions_come_from_a_column_or_a_symbol_on_the_line() {
        let text = rope("fn main() {\n    let total = sum(&items);\n}\n");
        let at = |input: Value| resolve_position(&text, &input);
        assert_eq!(at(json!({ "line": 2, "symbol": "sum" })), Ok(12 + 16));
        assert_eq!(at(json!({ "line": 2, "column": 9 })), Ok(12 + 8));
        // Whole words only: `total` isn't found inside `subtotal`.
        let words = rope("let subtotal = total;\n");
        assert_eq!(
            resolve_position(&words, &json!({ "line": 1, "symbol": "total" })),
            Ok(15)
        );
        // The last part of a path.
        let path = rope("use std::fs::read;\n");
        assert_eq!(
            resolve_position(&path, &json!({ "line": 1, "symbol": "fs::read" })),
            Ok(13)
        );
        assert_eq!(
            at(json!({ "line": 2, "symbol": "missing" })),
            Err("`missing` is not on line 2: `let total = sum(&items);`".into())
        );
        assert!(
            at(json!({ "line": 9, "symbol": "sum" }))
                .unwrap_err()
                .contains("out of range")
        );
        assert!(at(json!({ "line": 2 })).unwrap_err().contains("`symbol`"));
        assert!(
            at(json!({ "line": 2, "column": 99 }))
                .unwrap_err()
                .contains("out of range")
        );
    }

    #[test]
    fn paths_are_relative_to_the_root_and_must_exist() {
        let dir = std::env::temp_dir().join(format!("flux-claude-tools-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();
        let input = |path: &str| json!({ "path": path });
        assert_eq!(
            resolve_path(Some(&dir), &input("src/lib.rs")),
            Ok(dir.join("src/lib.rs"))
        );
        assert_eq!(
            resolve_path(Some(&dir), &input("./src/../src/lib.rs")),
            Ok(dir.join("src/lib.rs"))
        );
        assert_eq!(
            resolve_path(Some(&dir), &input("src/nope.rs")),
            Err("There is no file src/nope.rs.".into())
        );
        assert!(
            resolve_path(Some(&dir), &input("src"))
                .unwrap_err()
                .contains("folder")
        );
        assert_eq!(shown(&dir.join("src/lib.rs"), Some(&dir)), "src/lib.rs");
        assert_eq!(
            shown(Path::new("/elsewhere/a.rs"), Some(&dir)),
            "/elsewhere/a.rs"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn places_show_their_code() {
        let texts = HashMap::from([(
            canonical(Path::new("/p/src/lib.rs")),
            rope("pub fn total() -> u32 {\n    1\n}\n"),
        )]);
        let target = |line: u32, character: u32| NavTarget {
            path: PathBuf::from("/p/src/lib.rs"),
            range: lsp_types::Range::new(
                lsp_types::Position::new(line, character),
                lsp_types::Position::new(line, character + 5),
            ),
        };
        assert_eq!(
            format_places(&[target(1, 4), target(0, 7)], &texts, Some(Path::new("/p"))),
            "src/lib.rs:1:8  pub fn total() -> u32 {\nsrc/lib.rs:2:5  1\n"
        );
    }
}
