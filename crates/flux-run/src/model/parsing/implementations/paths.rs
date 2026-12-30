use crate::model::manifests::relative;
use crate::model::parsing::Paths;
use crate::{SourcePlace, TestLaunch};
use flux_platform::path_style::canonicalize;
use std::path::{Component, Path, PathBuf};

impl Paths {
    pub(in crate::model::parsing) fn new(launch: &TestLaunch) -> Self {
        let root = launch.root.clone();
        let canonical = canonicalize(&root).unwrap_or_else(|_| root.clone());
        let cwd = canonicalize(&launch.spec.cwd).unwrap_or_else(|_| launch.spec.cwd.clone());
        Self {
            root,
            canonical,
            cwd,
            stop: None,
            checked: Default::default(),
        }
    }

    pub(in crate::model::parsing) fn scope(&self, file: &str) -> String {
        let path = self.cwd.join(file.replace('\\', "/"));
        let mut clean = PathBuf::new();
        for part in path.components() {
            if part == Component::ParentDir {
                clean.pop();
            } else {
                clean.push(part)
            }
        }
        let name = relative(&self.canonical, &clean)
            .or_else(|| relative(&self.root, &clean))
            .unwrap_or_else(|| clean.to_string_lossy().replace('\\', "/"));
        if name.is_empty() { ".".into() } else { name }
    }

    pub(in crate::model::parsing) fn existing(&mut self, path: &Path) -> Option<PathBuf> {
        if let Some(result) = self.checked.get(path) {
            return result.clone();
        }
        if (!path.starts_with(&self.root) && !path.starts_with(&self.canonical))
            || path.components().any(|c| c == Component::ParentDir)
        {
            return None;
        }
        let result = canonicalize(path)
            .ok()
            .filter(|p| p.starts_with(&self.canonical) && p.is_file());
        if self.checked.len() < 8192 {
            self.checked.insert(path.to_owned(), result.clone());
        }
        result
    }

    pub(in crate::model::parsing) fn place(
        &self,
        text: &str,
        folder: &Path,
    ) -> Option<SourcePlace> {
        text.lines().find_map(|line| {
            let (_, _, file, n, c) = locations(line, self.stop.as_deref()).next()?;
            let path = folder.join(file);
            let scope = self.scope(path.to_str()?);
            if Path::new(&scope).is_absolute() {
                return None;
            }
            Some(SourcePlace {
                path: self.root.join(scope),
                line: Some(n),
                column: c,
            })
        })
    }

    pub(in crate::model::parsing) fn link(&mut self, text: &str, folder: &Path) -> String {
        if !text.contains(':') || text.contains("\x1b]8;") {
            return text.into();
        }
        let mut out = String::new();
        let mut from = 0;
        // A reporter can color even the colon between a file and its line.
        let (plain, offsets) = visible(text);
        let stop = self.stop.clone();
        for (start, end, file, n, c) in locations(&plain, stop.as_deref()) {
            let start = offsets.get(start).copied().unwrap_or(start);
            let end = offsets.get(end - 1).map_or(end, |i| i + 1);
            if start < from {
                continue;
            }
            let Some(path) = self
                .existing(&folder.join(&file))
                .or_else(|| self.existing(&self.root.join(file)))
            else {
                continue;
            };
            let path = path.to_string_lossy().replace('\\', "/");
            if path.chars().any(char::is_control) {
                continue;
            }
            let path = path.replace('%', "%25").replace(' ', "%20");
            let path = if path.starts_with('/') {
                path
            } else {
                format!("/{path}")
            };
            out.push_str(&text[from..start]);
            out.push_str(&format!(
                "\x1b]8;;file://{path}:{n}:{}\x1b\\{}\x1b]8;;\x1b\\",
                c.unwrap_or(1),
                &text[start..end]
            ));
            from = end;
        }
        out.push_str(&text[from..]);
        out
    }
}

fn digits(text: &str) -> Option<(u32, usize)> {
    let count = text.bytes().take_while(u8::is_ascii_digit).count();
    let n = text[..count].parse().ok()?;
    (n > 0).then_some((n, count))
}

/// Visit a field once. A colon in a drive or URL may precede the line number.
/// Check cancellation while scanning and before doing any filesystem work.
fn locations<'a>(
    text: &'a str,
    stop: Option<&'a std::sync::atomic::AtomicBool>,
) -> impl Iterator<Item = (usize, usize, String, u32, Option<u32>)> + 'a {
    let mut start = 0;
    let mut done = false;
    text.char_indices()
        .take_while(move |(i, c)| {
            (*c != ':' && i % 1024 != 0)
                || !stop.is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed))
        })
        .filter_map(move |(at, c)| {
            if matches!(
                c,
                '\n' | '\r' | '\t' | '(' | ')' | '\'' | '"' | '<' | '>' | ' '
            ) {
                start = at + 1;
                done = false;
                return None;
            }
            if done || c != ':' || at - start > 1024 {
                return None;
            }
            let (line, len) = digits(&text[at + 1..])?;
            done = true;
            let mut end = at + 1 + len;
            let column = text[end..]
                .strip_prefix(':')
                .and_then(digits)
                .map(|(n, len)| {
                    end += 1 + len;
                    n
                });
            let field = &text[start..at];
            let file = field.strip_prefix("file://").unwrap_or(field);
            if file.rsplit(['/', '\\']).next()?.contains(':') && !file.contains(":/") {
                return None;
            }
            if !file.contains('.') || file.ends_with('.') || file.contains('\x1b') {
                return None;
            }
            let file = if cfg!(windows)
                && file.starts_with('/')
                && file.as_bytes().get(2) == Some(&b':')
            {
                &file[1..]
            } else {
                file
            };
            Some((
                start,
                end,
                file.replace("%20", " ").replace('\\', "/"),
                line,
                column,
            ))
        })
}

fn visible(text: &str) -> (std::borrow::Cow<'_, str>, Vec<usize>) {
    if !text.contains("\x1b[") {
        return (text.into(), vec![]);
    }
    let mut plain = String::new();
    let mut offsets = Vec::new();
    let mut escape = false;
    for (i, c) in text.char_indices() {
        if c == '\x1b' {
            escape = true
        }
        if escape {
            escape = c != 'm';
            continue;
        }
        plain.push(c);
        offsets.extend(i..i + c.len_utf8());
    }
    (plain.into(), offsets)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_candidate_per_field_and_cancel() {
        let text = "a.b:1".repeat(110000);
        assert_eq!(locations(&text, None).count(), 1);
        let stop = std::sync::atomic::AtomicBool::new(false);
        let mut input = locations("a.b:1 a.b:2", Some(&stop));
        assert!(input.next().is_some());
        stop.store(true, std::sync::atomic::Ordering::Release);
        assert!(input.next().is_none());
    }
}
