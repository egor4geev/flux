use flux_core::Rope;
use flux_core::text::{CharClass, char_class, line_start};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A line of code in an answer is cut to this many characters.
pub(in crate::agents::model::tools) const MAX_CODE_CHARS: usize = 160;

// --- Paths and positions ---

/// Parses the path on the calling thread before the file checks.
pub(in crate::agents) fn requested_path<'a>(
    root: Option<&Path>,
    input: &'a Value,
) -> Result<(&'a str, PathBuf), String> {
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
    Ok((given, path))
}

/// `a/./b/../c` → `a/c`, without touching the disk (symlinks stay as the user sees them).
pub(in crate::agents) fn normalized(path: &Path) -> PathBuf {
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
pub(in crate::agents) fn shown(path: &Path, root: Option<&Path>) -> String {
    root.and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// 1-based line and column of a character index.
pub(in crate::agents) fn line_col(text: &Rope, pos: usize) -> (usize, usize) {
    let pos = pos.min(text.len_chars());
    let line = text.char_to_line(pos);
    (line + 1, pos - line_start(text, line) + 1)
}

/// The character index of `line` (1-based) and `column` or `symbol` on it.
pub(in crate::agents) fn resolve_position(text: &Rope, input: &Value) -> Result<usize, String> {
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
pub(in crate::agents::model::tools) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max - 1).collect();
    format!("{kept}…")
}

#[cfg(test)]
pub(in crate::agents) fn rope(text: &str) -> Rope {
    Rope::from_str(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
