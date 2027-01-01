use crate::model::manifests::{in_library, relative};
use crate::model::parsing::{NamedPlace, Paths};
use crate::{SourcePlace, TestLaunch};
use flux_platform::path_style::{canonicalize, file_url};
use percent_encoding::percent_decode_str;
use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

/// What a path in the output stands between.
const BOUNDS: &[char] = &['\n', '\r', '\t', '(', ')', '\'', '"', '<', '>', ' '];
/// Those of them that names of files have, and how many of them a name is read through.
const NAME_SIGNS: &[char] = &[' ', '(', ')', '\''];
const SIGNS_IN_NAME: usize = 8;
/// How many names are remembered as the project's files or not.
const CHECKED: usize = 8192;

impl Paths {
    pub(in crate::model::parsing) fn new(launch: &TestLaunch) -> Self {
        let root = launch.root.clone();
        let canonical = canonicalize(&root).unwrap_or_else(|_| root.clone());
        let cwd = canonicalize(&launch.spec.cwd).unwrap_or_else(|_| launch.spec.cwd.clone());
        let mut spaced = Vec::new();
        for folder in [&root, &canonical] {
            let native = folder.to_string_lossy();
            for spelling in [
                native.replace('\\', "/"),
                native.into_owned(),
                file_url(folder),
            ] {
                if spelling.contains(BOUNDS) && !spaced.contains(&spelling) {
                    spaced.push(spelling);
                }
            }
        }
        Self {
            root,
            canonical,
            cwd,
            spaced: spaced.into(),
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

    pub(in crate::model::parsing) fn existing(&self, path: &Path) -> Option<PathBuf> {
        if let Some(result) = self.checked.borrow().get(path) {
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
        let mut checked = self.checked.borrow_mut();
        if checked.len() < CHECKED {
            checked.insert(path.to_owned(), result.clone());
        }
        result
    }

    /// The project's file that `text` names at `named`, as it is spelled there, and where the name
    /// begins. A space or a bracket ends a name in a text, but the project can have a file with one:
    /// then the name begins earlier.
    fn file_at(&self, text: &str, named: &NamedPlace, folder: &Path) -> Option<(usize, PathBuf)> {
        let file = |file: &str| {
            let mut spelled = [folder.join(file), self.root.join(file)].into_iter();
            spelled.find(|path| self.existing(path).is_some())
        };
        let longer = |whole: bool| {
            earlier(text, named.start)
                .filter(move |start| is_whole(&text[*start..]) == whole)
                .find_map(|start| Some((start, file(&file_in(&text[start..named.path_end])?)?)))
        };
        // `/w/shop/my tests/a.js`: a shorter `tests/a.js` can be another file. And the `/a.js` of
        // `/w/shop/src (copy)/a.js` only looks like a whole path.
        let whole = Path::new(&named.file).is_absolute() && file(&named.file).is_some();
        let first = (!whole).then(|| longer(true));
        first
            .flatten()
            .or_else(|| Some((named.start, file(&named.file)?)))
            .or_else(|| {
                // Text like `12.5:30` names no file at all: such words don't cost a search each.
                let searched = self.checked.borrow().len() >= CHECKED;
                (!searched).then(|| longer(false)).flatten()
            })
    }

    /// Where a failure is: the first place in the project's own code that its text names. An
    /// assertion library stands above the test in a trace, and nobody wants its insides. `test`
    /// is the file of the test: its name is read whole, whatever signs it has.
    pub(in crate::model::parsing) fn place(
        &self,
        text: &str,
        folder: &Path,
        test: &str,
    ) -> Option<SourcePlace> {
        let mut whole = self.spaced.to_vec();
        if let Some(sign) = test.find(BOUNDS) {
            let name = test[..sign].rfind('/').map_or(0, |slash| slash + 1);
            whole.extend([test[name..].into(), test[name..].replace('/', "\\")]);
        }
        let mut missing = None;
        let found = text.lines().find_map(|line| {
            let named = locations(line, &whole, self.stop.as_deref()).next()?;
            let file = self.file_at(line, &named, folder);
            let exists = file.is_some();
            let path = file.map_or_else(|| folder.join(&named.file), |(_, path)| path);
            let scope = self.scope(path.to_str()?);
            if Path::new(&scope).is_absolute() || in_library(&scope) {
                return None;
            }
            let place = SourcePlace {
                path: self.root.join(scope),
                line: Some(named.line),
                column: named.column,
            };
            if !exists {
                missing.get_or_insert(place);
                return None;
            }
            Some(place)
        });
        found.or(missing)
    }

    pub(in crate::model::parsing) fn link(&self, text: &str, folder: &Path) -> String {
        if !text.contains(':') || text.contains("\x1b]8;") {
            return text.into();
        }
        let mut out = String::new();
        let mut from = 0;
        // A reporter can color even the colon between a file and its line.
        let (plain, offsets) = visible(text);
        for named in locations(&plain, &self.spaced, self.stop.as_deref()) {
            let Some((start, file)) = self.file_at(&plain, &named, folder) else {
                continue;
            };
            let start = offsets.get(start).copied().unwrap_or(start);
            let end = offsets.get(named.end - 1).map_or(named.end, |i| i + 1);
            let Some(path) = self.existing(&file).filter(|_| start >= from) else {
                continue;
            };
            out.push_str(&text[from..start]);
            // Dotted under the text: a place to click looks like one before the mouse is over it.
            out.push_str(&format!(
                "\x1b[4:4m\x1b]8;;{}:{}:{}\x1b\\{}\x1b]8;;\x1b\\\x1b[24m",
                file_url(&path),
                named.line,
                named.column.unwrap_or(1),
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

/// Where a longer name of a file could begin, the nearest place first: after the signs before
/// `start` that a name can have in it.
fn earlier(text: &str, start: usize) -> impl Iterator<Item = usize> + '_ {
    let before = &text[text.floor_char_boundary(start.saturating_sub(512))..start];
    let own = before
        .rfind(|c| BOUNDS.contains(&c) && !NAME_SIGNS.contains(&c))
        .map_or(before, |at| &before[at + 1..]);
    let begins = (own.len() < before.len() || own.len() == start).then_some(start - own.len());
    own.match_indices(NAME_SIGNS)
        .rev()
        .map(move |(at, _)| start - own.len() + at + 1)
        .take(SIGNS_IN_NAME)
        .chain(begins)
        .filter(move |at| *at < start && !text[*at..].starts_with([' ', ')']))
}

/// A path from the disk itself, not from a folder.
fn is_whole(field: &str) -> bool {
    let drive = field.as_bytes().get(1..3);
    field.starts_with('/')
        || field.starts_with("file://")
        || cfg!(windows) && matches!(drive, Some(b":\\" | b":/"))
}

/// The file a field names. A URL writes most signs as `%XX`; any other path is as it is.
fn file_in(field: &str) -> Option<String> {
    let file = match field.strip_prefix("file://") {
        Some(url) => percent_decode_str(url).decode_utf8_lossy(),
        None => Cow::Borrowed(field),
    };
    if file.rsplit(['/', '\\']).next()?.contains(':') && !file.contains(":/") {
        return None;
    }
    if !file.contains('.') || file.ends_with('.') || file.contains('\x1b') {
        return None;
    }
    let drive = cfg!(windows) && file.starts_with('/') && file.as_bytes().get(2) == Some(&b':');
    let file = if drive { &file[1..] } else { &file[..] };
    Some(file.replace('\\', "/"))
}

/// Visit a field once. A colon in a drive or URL may precede the line number.
/// Check cancellation while scanning and before doing any filesystem work.
/// `spaced` folders are parts of a field with all the signs in their names.
fn locations<'a>(
    text: &'a str,
    spaced: &[String],
    stop: Option<&'a std::sync::atomic::AtomicBool>,
) -> impl Iterator<Item = NamedPlace> + 'a {
    let mut whole: Vec<_> = spaced
        .iter()
        .flat_map(|folder| text.match_indices(folder.as_str()))
        .map(|(at, folder)| at..at + folder.len())
        .collect();
    whole.sort_by_key(|folder| folder.start);
    let mut whole = whole.into_iter().peekable();
    let mut brackets = 0;
    let mut start = 0;
    let mut done = false;
    text.char_indices()
        .take_while(move |(i, c)| {
            (*c != ':' && i % 1024 != 0)
                || !stop.is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed))
        })
        .filter_map(move |(at, c)| {
            if BOUNDS.contains(&c) {
                while whole.next_if(|folder| folder.end <= at).is_some() {}
                if whole.peek().is_some_and(|folder| folder.contains(&at)) {
                    return None;
                }
                // `app/(shop)/cart.ts`: after a slash a bracket opens a folder's name.
                if c == '(' && text[..at].ends_with(['/', '\\']) {
                    brackets += 1;
                    return None;
                }
                if c == ')' && brackets > 0 {
                    brackets -= 1;
                    return None;
                }
                brackets = 0;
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
            Some(NamedPlace {
                start,
                path_end: at,
                end,
                file: file_in(&text[start..at])?,
                line,
                column,
            })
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
    fn a_folder_with_spaces_stays_whole() {
        let found = |text: &str| -> Vec<(String, u32)> {
            let spaced = ["/w/my project (1)".to_string()];
            locations(text, &spaced, None)
                .map(|named| {
                    let place = &text[named.start..named.end];
                    assert_eq!(place.split(':').next_back(), Some("7"));
                    (named.file, named.line)
                })
                .collect()
        };
        assert_eq!(
            found("at f (/w/my project (1)/a.js:3:7) and /w/my project (1)/b c.js:7"),
            [("/w/my project (1)/a.js".into(), 3), ("c.js".into(), 7)]
        );
        assert_eq!(found("(/w/my project (1)):7"), []);
    }

    #[test]
    fn a_bracket_after_a_slash_opens_a_folders_name() {
        let found = |text: &str| -> Vec<(String, u32)> {
            locations(text, &[], None)
                .map(|named| (named.file, named.line))
                .collect()
        };
        for (text, file) in [
            ("at f (/w/app/(shop)/a.js:3:7)", "/w/app/(shop)/a.js"),
            ("(app/(shop)/(.)photo/a.js:3)", "app/(shop)/(.)photo/a.js"),
            (r"at C:\w\app\(shop)\a.js:3:7", "C:/w/app/(shop)/a.js"),
            ("app/(shop/a.js:3 b", "app/(shop/a.js"),
            ("see docs/(shop) and a.js:3", "a.js"),
        ] {
            assert_eq!(found(text), [(file.to_string(), 3)], "{text}");
        }
        assert_eq!(
            found("(a.js:3)(b.js:4) c.js:5)"),
            [("a.js".into(), 3), ("b.js".into(), 4), ("c.js".into(), 5)]
        );
    }

    #[test]
    fn one_candidate_per_field_and_cancel() {
        let text = "a.b:1".repeat(110000);
        assert_eq!(locations(&text, &[], None).count(), 1);
        let stop = std::sync::atomic::AtomicBool::new(false);
        let mut input = locations("a.b:1 a.b:2", &[], Some(&stop));
        assert!(input.next().is_some());
        stop.store(true, std::sync::atomic::Ordering::Release);
        assert!(input.next().is_none());
    }
}
