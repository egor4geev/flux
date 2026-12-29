//! What of an answer still arriving can be typed already. Its last bytes may be half of a word, a
//! link without its address, the first line of a table: shown as they are, they would turn into
//! something else a moment later. So the end that isn't clear yet waits, and markup that is only
//! not closed yet — bold, code — is closed here.

use flux_base::markdown::{
    CalloutKind, TextColor, fence_start, heading_level, is_fence_end, list_marker, task_marker,
};

use crate::model::transcript::OpenMarkup;

/// A word longer than this (an address, a language without spaces) isn't waited for.
const LONGEST_WORD: usize = 48;

/// Markup open for longer than this is just characters.
const LONGEST_MARKUP: usize = 400;

/// The start of the received `text` that reads the same whatever comes next, its open markup
/// closed.
pub(crate) fn typable(text: &str) -> String {
    let text = &text[..whole_words(text)];
    match open_fence(text) {
        Some(fence) => inside_code(text, fence),
        None => prose(text),
    }
}

/// Where the last whole word of `text` ends.
fn whole_words(text: &str) -> usize {
    use unicode_segmentation::UnicodeSegmentation;
    let word = text
        .char_indices()
        .rev()
        .find(|(_, char)| char.is_whitespace())
        .map_or(0, |(at, char)| at + char.len_utf8());
    if text.len() - word <= LONGEST_WORD {
        return word;
    }
    // The last letter may still get an accent or a second half.
    text.grapheme_indices(true)
        .next_back()
        .map_or(0, |(at, _)| at)
}

/// The fence of the code block `text` ends in: the fence and whether a block inside it is open.
fn open_fence(text: &str) -> Option<(&str, bool)> {
    let whole = &text[..text.rfind('\n').map_or(0, |at| at + 1)];
    let mut open: Option<(&str, usize)> = None;
    for line in whole.lines() {
        let line = line.trim_start();
        match &mut open {
            None => open = fence_start(line).map(|(fence, _)| (fence, 0)),
            Some((fence, inner)) if is_fence_end(line, fence) => {
                if *inner == 0 {
                    open = None;
                } else {
                    *inner -= 1;
                }
            }
            Some((fence, inner)) => {
                if fence_start(line)
                    .is_some_and(|(other, info)| other.starts_with(*fence) && !info.is_empty())
                {
                    *inner += 1;
                }
            }
        }
    }
    open.map(|(fence, inner)| (fence, inner > 0))
}

/// Code goes as it is; a line that may close the block waits for its end.
fn inside_code(text: &str, (fence, inner): (&str, bool)) -> String {
    let line = text.rfind('\n').map_or(0, |at| at + 1);
    let marker = fence.chars().next().unwrap_or('`');
    let text = match text[line..].trim_start().starts_with(marker) {
        true => &text[..line],
        false => text,
    };
    if inner {
        return text.to_string();
    }
    // With the block closed, blocks inside it that are over read as the code they are.
    format!("{}\n{fence}", text.strip_suffix('\n').unwrap_or(text))
}

fn prose(text: &str) -> String {
    let line = text.rfind('\n').map_or(0, |at| at + 1);
    let text = match is_unclear(&text[line..]) {
        true => &text[..line],
        false => text,
    };
    let text = without_table_head(text);
    let block = last_block(text);
    let (kept, closers) = close_markup(&text[block..]);
    if kept == 0 {
        // Nothing of the block is clear, its marker neither.
        let line = text[..block].rfind('\n').map_or(0, |at| at + 1);
        return text[..line].trim_end().to_string();
    }
    let mut kept = text[..block + kept].to_string();
    // The backslash of a hard break shows only until the next line.
    if closers.is_empty() && kept.ends_with('\\') && !kept.ends_with("\\\\") {
        kept.pop();
    }
    kept + &closers
}

/// The start of a line that may become something else: a list's marker, a task box, a callout
/// header, a rule, a fence, a row.
fn is_unclear(line: &str) -> bool {
    let line = line.trim_start();
    if line.starts_with(['|', '`', '~']) && (line.starts_with('|') || fence_start(line).is_some()) {
        return true;
    }
    if line
        .chars()
        .all(|char| char.is_ascii_digit() || char.is_whitespace() || "#*-_+>`~=.):".contains(char))
    {
        return true;
    }
    if let Some((_, rest)) = list_marker(line)
        && is_incomplete_task(rest)
    {
        return true;
    }
    if let Some(rest) = line.strip_prefix('>') {
        let rest = rest.trim_start();
        if rest.starts_with('[')
            && (!rest.contains(']') || matches!(CalloutKind::parse_header(rest), Some((_, ""))))
        {
            return true;
        }
    }
    false
}

/// Whether `rest` after a list marker is an incomplete or empty task box (`[`, `[x`, `[x]`, `[ ]`).
fn is_incomplete_task(rest: &str) -> bool {
    let trimmed = rest.trim_end();
    matches!(trimmed, "[" | "[x" | "[X" | "[ ]" | "[x]" | "[X]")
}

/// The first row of a table reads as text until the row under it is there.
fn without_table_head(text: &str) -> &str {
    if !text.ends_with('\n') {
        return text;
    }
    let mut rows = text.trim_end_matches('\n').rsplit('\n');
    let is_row = |line: Option<&str>| line.is_some_and(|line| line.trim_start().starts_with('|'));
    let last = rows.next();
    if text.ends_with("\n\n") || !is_row(last) || is_row(rows.next()) {
        return text;
    }
    &text[..text.len() - 1 - last.map_or(0, str::len)]
}

/// Where the text of the last block starts: after its marker for a list/task item, or after
/// `> [!kind] ` for a callout header.
fn last_block(text: &str) -> usize {
    let mut start = text.len();
    for line in text.split_inclusive('\n').rev() {
        let raw = line.trim_end_matches('\n');
        let own = raw.trim_start();
        if own.is_empty() {
            if start == text.len() {
                start -= line.len();
                continue;
            }
            break;
        }
        if start < text.len()
            && (heading_level(own).is_some()
                || own.starts_with('|')
                || fence_start(own).is_some()
                || own
                    .strip_prefix('>')
                    .is_some_and(|rest| CalloutKind::parse_header(rest.trim_start()).is_some()))
        {
            break;
        }
        start -= line.len();
        if let Some((_, rest)) = list_marker(own) {
            let body = task_marker(rest).map_or(rest, |(_, body)| body);
            return start + raw.len() - body.len();
        }
        if let Some(rest) = own.strip_prefix('>') {
            let after_gt = rest.strip_prefix(' ').unwrap_or(rest);
            if CalloutKind::parse_header(after_gt).is_some()
                && let Some(close) = after_gt.find(']')
            {
                let title_tail = after_gt[close + 1..].trim_start();
                return start + raw.len() - title_tail.len();
            }
        }
        if heading_level(own).is_some() {
            break;
        }
    }
    start
}

/// How much of a block's text is clear, and what closes the markup open at its end.
fn close_markup(text: &str) -> (usize, String) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let is_long = |index: usize| text.len() - chars[index].0 > LONGEST_MARKUP;
    let mut opened: Vec<OpenMarkup> = Vec::new();
    let mut bracket_depth = 0usize;
    let mut code = String::new();
    let mut cut = text.len();
    let mut index = 0;
    while index < chars.len() {
        let (at, char) = chars[index];
        match char {
            '\\' => index += 2,
            '`' => match step_backtick(text, &chars, index, is_long(index)) {
                Ok(next) => index = next,
                Err((stop, closer)) => {
                    cut = stop;
                    code = closer;
                    break;
                }
            },
            '*' | '_' => match step_emphasis(&chars, index, is_long(index), &mut opened) {
                Some(next) => index = next,
                None => {
                    cut = at;
                    break;
                }
            },
            '~' | '=' if run_at(&chars, index) == 2 => {
                match step_double_delim(&chars, index, is_long(index), &mut opened) {
                    Some(next) => index = next,
                    None => {
                        cut = at;
                        break;
                    }
                }
            }
            ':' => match color_open_at(&chars, index) {
                Some(tag_chars) if !is_long(index) => {
                    if opened.iter().any(|open| open.close == "]") {
                        cut = at;
                        break;
                    }
                    opened.push(OpenMarkup {
                        at,
                        open_len: tag_chars,
                        close: "]",
                    });
                    index += tag_chars;
                }
                _ => index += 1,
            },
            '[' => match link_end(&chars, index) {
                Some(end) => {
                    if end == index + 1 && opened.iter().any(|open| open.close == "]") {
                        bracket_depth += 1;
                    }
                    index = end;
                }
                None if is_long(index) => index += 1,
                None => {
                    cut = at;
                    break;
                }
            },
            ']' => {
                if bracket_depth > 0 {
                    bracket_depth -= 1;
                } else if let Some(open) = opened.iter().rposition(|open| open.close == "]") {
                    opened.truncate(open);
                }
                index += 1;
            }
            '<' => {
                let rest = &text[at..];
                if !rest.contains(|char: char| char == '>' || char.is_whitespace()) {
                    cut = at;
                    break;
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    let mut kept = text[..cut].trim_end().len();
    while let Some(open) = opened.pop_if(|open| open.at + open.open_len >= kept) {
        kept = text[..open.at].trim_end().len();
    }
    let closers: String = opened.iter().rev().map(|open| open.close).collect();
    (kept, code + &closers)
}

fn run_at(chars: &[(usize, char)], index: usize) -> usize {
    let char = chars[index].1;
    chars[index..]
        .iter()
        .take_while(|(_, c)| *c == char)
        .count()
}

fn step_backtick(
    text: &str,
    chars: &[(usize, char)],
    index: usize,
    long: bool,
) -> Result<usize, (usize, String)> {
    let at = chars[index].0;
    let run = run_at(chars, index);
    if let Some(end) = code_end(chars, index + run, run) {
        return Ok(end);
    }
    if long {
        return Ok(index + run);
    }
    // A backtick at the end would join the ones that close it.
    let inside = text[at + run..].trim_end_matches(|c: char| c == '`' || c.is_whitespace());
    if inside.is_empty() {
        Err((at, String::new()))
    } else {
        Err((at + run + inside.len(), "`".repeat(run)))
    }
}

fn step_emphasis(
    chars: &[(usize, char)],
    index: usize,
    long: bool,
    opened: &mut Vec<OpenMarkup>,
) -> Option<usize> {
    let (at, char) = chars[index];
    let run = run_at(chars, index);
    let before = index.checked_sub(1).map(|before| chars[before].1);
    let after = chars.get(index + run).map(|(_, char)| *char);
    let is_word = |char: Option<char>| char.is_some_and(char::is_alphanumeric);
    let closes =
        before.is_some_and(|before| !before.is_whitespace()) && (char == '*' || !is_word(after));
    let open = opened.iter().rposition(|open| open.close.starts_with(char));
    if let Some(open) = open.filter(|open| closes && run >= opened[*open].close.len()) {
        let len = opened[open].close.len();
        opened.truncate(open);
        return Some(index + len);
    }
    if after.is_none_or(char::is_whitespace) || is_word(before) || long {
        return Some(index + run);
    }
    if open.is_some() {
        return None;
    }
    let run = run.min(3);
    opened.push(OpenMarkup {
        at,
        open_len: run,
        close: emphasis_closer(char, run),
    });
    Some(index + run)
}

fn step_double_delim(
    chars: &[(usize, char)],
    index: usize,
    long: bool,
    opened: &mut Vec<OpenMarkup>,
) -> Option<usize> {
    let (at, char) = chars[index];
    let close = if char == '~' { "~~" } else { "==" };
    let before = index.checked_sub(1).map(|before| chars[before].1);
    let after = chars.get(index + 2).map(|(_, char)| *char);
    let closes = before.is_some_and(|before| !before.is_whitespace());
    let open = opened.iter().rposition(|open| open.close == close);
    if let Some(open) = open.filter(|_| closes) {
        opened.truncate(open);
        return Some(index + 2);
    }
    // A comparison (`x==0`, `a !== b`) is no highlight, as the parser sees it.
    let compared =
        char == '=' && before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '!' | '<' | '>'));
    if after.is_none_or(|c| c.is_whitespace() || c == char) || compared || long {
        return Some(index + 2);
    }
    if open.is_some() {
        return None;
    }
    opened.push(OpenMarkup {
        at,
        open_len: 2,
        close,
    });
    Some(index + 2)
}

fn emphasis_closer(marker: char, run: usize) -> &'static str {
    match (marker, run) {
        ('*', 1) => "*",
        ('*', 2) => "**",
        ('*', _) => "***",
        ('_', 1) => "_",
        ('_', 2) => "__",
        _ => "___",
    }
}

/// If `chars[index..]` starts a valid `:color[` opening tag (not preceded by `:` or alphanumeric),
/// returns its ASCII length in chars/bytes.
fn color_open_at(chars: &[(usize, char)], index: usize) -> Option<usize> {
    if index > 0 {
        let prev = chars[index - 1].1;
        if prev == ':' || prev.is_alphanumeric() {
            return None;
        }
    }
    let mut end = index + 1;
    while end < chars.len() && chars[end].1.is_ascii_lowercase() && end - index <= 8 {
        end += 1;
    }
    if chars.get(end).map(|(_, c)| *c) != Some('[') {
        return None;
    }
    let name: String = chars[index + 1..end].iter().map(|(_, c)| *c).collect();
    TextColor::parse(&name)?;
    Some(end - index + 1)
}

/// After the run of exactly `run` backticks that closes the code from `from`.
fn code_end(chars: &[(usize, char)], from: usize, run: usize) -> Option<usize> {
    let mut index = from;
    while index < chars.len() {
        let length = chars[index..]
            .iter()
            .take_while(|(_, char)| *char == '`')
            .count();
        if length == run {
            return Some(index + run);
        }
        index += length.max(1);
    }
    None
}

/// Where to go on after the `[` at `start`: past its link, or past the bracket that isn't one's;
/// `None` while that isn't clear.
fn link_end(chars: &[(usize, char)], start: usize) -> Option<usize> {
    let label = closing(chars, start, '[', ']')?;
    match chars.get(label)?.1 {
        '(' => closing(chars, label, '(', ')'),
        '[' => closing(chars, label, '[', ']'),
        _ => Some(start + 1),
    }
}

/// After the bracket that closes the one at `start`.
fn closing(chars: &[(usize, char)], start: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    let mut index = start;
    while index < chars.len() {
        match chars[index].1 {
            '\\' => index += 1,
            char if char == open => depth += 1,
            char if char == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(index + 1);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::transcript::shown_text;
    use flux_base::markdown::parse;

    /// Every start of `text`, as it may arrive, reads as a start of the whole.
    fn assert_steady(text: &str) {
        let whole = shown_text(&parse(text));
        let mut last = 0;
        for (at, _) in text.char_indices() {
            let shown = shown_text(&parse(&typable(&text[..at])));
            assert!(
                whole.starts_with(&shown),
                "{:?} shows {shown:?}, the whole is {whole:?}",
                &text[..at]
            );
            assert!(
                shown.len() >= last,
                "{:?} takes back: {shown:?}",
                &text[..at]
            );
            last = shown.len();
        }
    }

    #[test]
    fn what_shows_never_changes() {
        for text in [
            "Просто текст, 2 + 2 = 4. И ещё строка\nпродолжение абзаца.\n\nВторой абзац.",
            "A **bold text here** and *italic text* and ***both of them*** end.",
            "A **bold `code inside` tail** and _under score_, snake_case_name and 2 * 3 * 4.",
            "See [the long label](https://example.com/a_b/c?d=e) and [x] and a[0] of it.",
            "**Bold [link label](https://example.com) after** text",
            "An `inline code with spaces` and ``a ` tick`` here.",
            "# Title of it\n\nText\n\n## Second **title** here\nand text right after",
            "- one item\n- two **bold item** end\n  - nested item\n\n1. first\n2. second [a b](u)\n",
            "> quote line\n> and more\n\n---\n\nafter the rule",
            "Before:\n\n```rust\nfn main() {\n    let a = \"```\";\n}\n```\n\nAfter `it` all.",
            "| Name | Value |\n|---|:---:|\n| a **b** | `c` |\n| long cell | [x](u) |\n\nEnd.",
            "Table next\n| a | b |\n|---|---|\n| 1 | 2 |",
            "Address <https://example.com/path> and Vec<T> and a < b.",
            "Семья 👨‍👩‍👧‍👦 и флаг 🇫🇮, *курсив* — «кавычки».",
            "Escaped \\*stars\\* and hard\\\nbreak and  \nspaces",
        ] {
            assert_steady(text);
        }
    }

    #[test]
    fn open_markup_is_closed_at_once() {
        assert_eq!(typable("a **bold te"), "a **bold**");
        assert_eq!(typable("run `cargo test --"), "run `cargo test`");
        assert_eq!(typable("a **b `c d"), "a **b `c`**");
        assert_eq!(typable("a ~~old wo"), "a ~~old~~");
        assert_eq!(typable("a ==key wo"), "a ==key==");
        assert_eq!(typable("if x==0 the"), "if x==0");
        assert_eq!(typable("a :green[all go"), "a :green[all]");
        assert_eq!(
            typable("a :orange[very **imp te"),
            "a :orange[very **imp**]"
        );
    }

    #[test]
    fn new_markup_streams_steadily_at_every_character() {
        for text in [
            "# Что умеет разметка\n\nЗаголовки трёх размеров, **жирный**, *курсив*, ~~зачёркнутый~~, `код` и ==выделение маркером==.",
            "## Цвет\n\n:green[Зелёный], :red[красный], :orange[оранжевый], :blue[синий], :violet[фиолетовый] и :gray[серый].",
            "### Списки и дела\n\n1. Порядок важен\n2. Внутри\n  - вложенный\n- [x] сделано\n- [ ] осталось",
            "> [!note] Выноски\n> Пять видов: заметка, совет, важно, внимание, осторожно.",
            "> [!warning] Цвет не один\n> Рядом с цветом стоит слово или знак.",
            "> [!tip]\n> Без заголовка, но с ==маркером== и :green[цветом].",
            "В коде `:green[raw]` и `==raw==`, а a == b == c и std::green[0] — обычный текст.",
            "Ссылка :blue[см. [доки](https://example.com) и arr[0]] готова.",
        ] {
            assert_steady(text);
        }
        // Incomplete task box and callout header wait until clear.
        assert_eq!(typable("text\n- [x"), "text");
        assert_eq!(typable("text\n- [x] "), "text");
        assert_eq!(typable("text\n> [!no"), "text");
        assert_eq!(typable("text\n> [!note] "), "text");
    }

    #[test]
    fn the_unclear_end_waits() {
        assert_eq!(typable("see [the label](https://exa"), "see");
        assert_eq!(typable("text\n- "), "text");
        assert_eq!(typable("text\n\n| a | b |\n"), "text\n\n".trim_end());
        assert_eq!(typable("text\n\n``"), "text");
        // Not for ever: a bracket that nothing closes is a bracket.
        let long = format!("see [the {}", "word ".repeat(100));
        assert!(typable(&long).len() > 400);
        // Neither is a language without spaces.
        assert!(typable(&"漢".repeat(40)).len() > 100);
    }

    #[test]
    fn code_shows_while_its_block_is_open() {
        let shown = parse(&typable("```rust\nlet a = 1;\nlet b"));
        assert_eq!(shown_text(&shown), "let a = 1;\nlet");
        assert_eq!(shown.len(), 1);
    }
}
