use flux_core::text::{line_end, line_start};
use flux_core::{Assoc, ChangeSet, Range, Rope, Selection, Transaction};
use flux_syntax::Syntax;

/// Handles single-character bracket/quote typing before falling back to plain insertion:
/// - wraps non-empty selections with matching pairs `(…)`, `[…]`, `{…}`, `"…"`, `'…'`, `` `…` ``;
/// - skips over an already-present closing delimiter `)`, `]`, `}`, `>` (C/C++ `#include`), or a
///   closing quote (`"`, `'`, `` ` ``) when the cursor is inside a string of that quote;
/// - auto-closes `(`, `[`, `{`, `"`, `'`, `` ` `` (and `<` ONLY in C/C++ `#include <`).
///
/// Returns `None` when the typed character should be inserted normally.
pub fn type_pair(
    text: &Rope,
    selection: &Selection,
    typed: &str,
    language: Option<&str>,
    syntax: Option<&Syntax>,
) -> Option<Transaction> {
    let mut chars = typed.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if !matches!(
        ch,
        '(' | '[' | '{' | '"' | '\'' | '`' | ')' | ']' | '}' | '<' | '>'
    ) {
        return None;
    }
    if selection.iter().any(|r| !r.is_empty()) {
        let close = wrap_close_for(ch, language)?;
        return wrap_selection(text, selection, ch, close);
    }
    if matches!(ch, ')' | ']' | '}' | '>') {
        return skip_closing(text, selection, ch, language);
    }
    if matches!(ch, '"' | '\'' | '`') {
        if ch == '`' && !supports_backtick(language) {
            return None;
        }
        if selection
            .iter()
            .all(|r| can_skip_quote(text, r.head, ch, language))
        {
            return advance_cursors(text, selection);
        }
        if selection
            .iter()
            .all(|r| can_open_quote(text, r.head, ch, language, syntax))
        {
            return insert_pair(text, selection, ch, ch);
        }
        return None;
    }
    if ch == '<' {
        if matches!(language, Some("c" | "cpp"))
            && selection
                .iter()
                .all(|r| on_include_angle_open(text, r.head))
        {
            return insert_pair(text, selection, '<', '>');
        }
        return None;
    }
    let close = match ch {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    if selection.iter().all(|r| can_open_after(text, r.head)) {
        return insert_pair(text, selection, ch, close);
    }
    None
}

/// Backspace between an empty pair (`(|)`, `[|]`, `{|}`, `"|"`, `'|'`, `` `|` ``, or C/C++
/// `#include <|>`) removes both characters in one step. Returns `None` for normal Backspace.
pub fn delete_pair(
    text: &Rope,
    selection: &Selection,
    language: Option<&str>,
) -> Option<Transaction> {
    if !selection
        .iter()
        .all(|r| r.is_empty() && is_between_empty_pair(text, r.head, language))
    {
        return None;
    }
    let changes = ChangeSet::from_changes(
        text.len_chars(),
        selection.iter().map(|r| (r.head - 1, r.head + 1, None)),
    );
    let next = selection.transform(|r| Range::point(changes.map_pos(r.head - 1, Assoc::Before)));
    Some(Transaction::new(changes).with_selection(next))
}

fn supports_backtick(language: Option<&str>) -> bool {
    matches!(
        language,
        Some(
            "javascript"
                | "typescript"
                | "jsx"
                | "tsx"
                | "vue"
                | "svelte"
                | "astro"
                | "go"
                | "markdown"
        )
    )
}

fn wrap_close_for(ch: char, language: Option<&str>) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        '\'' if language != Some("rust") => Some('\''),
        '`' if supports_backtick(language) => Some('`'),
        _ => None,
    }
}

fn wrap_selection(
    text: &Rope,
    selection: &Selection,
    open: char,
    close: char,
) -> Option<Transaction> {
    let mut changes = Vec::new();
    for range in selection.iter() {
        if range.is_empty() {
            changes.push((range.head, range.head, Some(open.to_string())));
        } else {
            let inner = text.slice(range.from()..range.to()).to_string();
            changes.push((
                range.from(),
                range.to(),
                Some(format!("{open}{inner}{close}")),
            ));
        }
    }
    let change_set = ChangeSet::from_changes(text.len_chars(), changes);
    let ranges = selection
        .iter()
        .map(|range| {
            if range.is_empty() {
                Range::point(change_set.map_pos(range.head, Assoc::After))
            } else {
                let start = change_set.map_pos(range.from(), Assoc::Before) + 1;
                let end = change_set.map_pos(range.to(), Assoc::After) - 1;
                if range.head >= range.anchor {
                    Range::new(start, end)
                } else {
                    Range::new(end, start)
                }
            }
        })
        .collect();
    Some(
        Transaction::new(change_set)
            .with_selection(Selection::new(ranges, selection.primary_index())),
    )
}

fn insert_pair(text: &Rope, selection: &Selection, open: char, close: char) -> Option<Transaction> {
    let pair = format!("{open}{close}");
    let changes = ChangeSet::from_changes(
        text.len_chars(),
        selection
            .iter()
            .map(|r| (r.head, r.head, Some(pair.clone()))),
    );
    let next = selection.transform(|r| Range::point(changes.map_pos(r.head, Assoc::Before) + 1));
    Some(Transaction::new(changes).with_selection(next))
}

fn advance_cursors(text: &Rope, selection: &Selection) -> Option<Transaction> {
    let next = selection.transform(|r| Range::point(r.head + 1));
    Some(Transaction::new(ChangeSet::identity(text.len_chars())).with_selection(next))
}

fn skip_closing(
    text: &Rope,
    selection: &Selection,
    close: char,
    language: Option<&str>,
) -> Option<Transaction> {
    let ok = selection.iter().all(|r| {
        if r.head >= text.len_chars() || text.char(r.head) != close {
            return false;
        }
        if close == '>' {
            return matches!(language, Some("c" | "cpp")) && on_include_line(text, r.head);
        }
        let open = match close {
            ')' => '(',
            ']' => '[',
            '}' => '{',
            _ => return false,
        };
        let line = text.char_to_line(r.head);
        let slice = text.slice(line_start(text, line)..line_end(text, line));
        let mut opens = 0usize;
        let mut closes = 0usize;
        for c in slice.chars() {
            if c == open {
                opens += 1;
            } else if c == close {
                closes += 1;
            }
        }
        opens <= closes
    });
    if !ok {
        return None;
    }
    let next = selection.transform(|r| Range::point(r.head + 1));
    Some(Transaction::new(ChangeSet::identity(text.len_chars())).with_selection(next))
}

/// Counts unescaped occurrences of `quote` on `pos`'s line strictly before `pos`.
fn unescaped_quotes_before(text: &Rope, pos: usize, quote: char) -> usize {
    let line = text.char_to_line(pos);
    let start = line_start(text, line);
    let mut count = 0usize;
    let mut escaped = false;
    for ch in text.slice(start..pos).chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            count += 1;
        }
    }
    count
}

/// Whether the character immediately after `pos` allows auto-closing an opening bracket or quote:
/// end of line, horizontal whitespace, closing bracket, `; : , . = > <`, or a quote when the
/// cursor is currently inside a string delimited by that quote.
fn can_open_after(text: &Rope, pos: usize) -> bool {
    let line = text.char_to_line(pos);
    if pos >= line_end(text, line) {
        return true;
    }
    match text.char(pos) {
        ' ' | '\t' | ')' | ']' | '}' | ';' | ':' | ',' | '.' | '=' | '>' | '<' => true,
        q @ ('"' | '\'' | '`') => unescaped_quotes_before(text, pos, q) % 2 == 1,
        _ => false,
    }
}

fn can_skip_quote(text: &Rope, pos: usize, quote: char, language: Option<&str>) -> bool {
    if quote == '\'' && language == Some("rust") {
        return false;
    }
    pos < text.len_chars()
        && text.char(pos) == quote
        && !is_escaped(text, pos)
        && unescaped_quotes_before(text, pos, quote) % 2 == 1
}

fn can_open_quote(
    text: &Rope,
    pos: usize,
    quote: char,
    language: Option<&str>,
    syntax: Option<&Syntax>,
) -> bool {
    if quote == '\'' && language == Some("rust") {
        return false;
    }
    if is_escaped(text, pos) || unescaped_quotes_before(text, pos, quote) % 2 == 1 {
        return false;
    }
    if pos > 0 {
        let prev = text.char(pos - 1);
        if prev == quote {
            return false;
        }
        if (prev.is_alphanumeric() || prev == '_') && !is_string_prefix(text, pos, quote, language)
        {
            return false;
        }
    }
    if !can_open_after(text, pos) || inside_comment(text, pos, syntax) {
        return false;
    }
    true
}

fn is_string_prefix(text: &Rope, pos: usize, quote: char, language: Option<&str>) -> bool {
    if quote == '`' {
        return matches!(
            language,
            Some("javascript" | "typescript" | "jsx" | "tsx" | "vue" | "svelte" | "astro")
        );
    }
    let line = text.char_to_line(pos);
    let before = text.slice(line_start(text, line)..pos).to_string();
    let word: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    match language {
        Some("python") => {
            let lower = word.to_ascii_lowercase();
            matches!(
                lower.as_str(),
                "f" | "r" | "b" | "u" | "fr" | "rf" | "br" | "rb"
            )
        }
        Some("rust") if quote == '"' => matches!(word.as_str(), "b" | "c" | "r" | "br" | "cr"),
        Some("c" | "cpp") if quote == '"' => {
            matches!(
                word.as_str(),
                "L" | "u" | "U" | "u8" | "R" | "LR" | "uR" | "UR" | "u8R"
            )
        }
        Some("c" | "cpp") => matches!(word.as_str(), "L" | "u" | "U" | "u8"),
        _ => false,
    }
}

fn is_escaped(text: &Rope, pos: usize) -> bool {
    let mut backslashes = 0usize;
    let mut cursor = pos;
    while cursor > 0 && text.char(cursor - 1) == '\\' {
        backslashes += 1;
        cursor -= 1;
    }
    backslashes % 2 == 1
}

fn inside_comment(text: &Rope, pos: usize, syntax: Option<&Syntax>) -> bool {
    let Some(syntax) = syntax else {
        return false;
    };
    let byte = text.char_to_byte(pos.min(text.len_chars()));
    let (_, Some(tree)) = syntax.tree_at(byte) else {
        return false;
    };
    let Some(mut node) = tree.root_node().descendant_for_byte_range(byte, byte) else {
        return false;
    };
    loop {
        if matches!(
            node.kind(),
            "comment" | "line_comment" | "block_comment" | "html_comment"
        ) && node.start_byte() < byte
        {
            return true;
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        node = parent;
    }
}

fn on_include_line(text: &Rope, pos: usize) -> bool {
    let line = text.char_to_line(pos);
    let start = line_start(text, line);
    let prefix = text.slice(start..pos).to_string();
    let trimmed = prefix.trim_start();
    trimmed
        .strip_prefix('#')
        .is_some_and(|rest| rest.trim_start().starts_with("include"))
}

fn on_include_angle_open(text: &Rope, pos: usize) -> bool {
    let line = text.char_to_line(pos);
    let start = line_start(text, line);
    let prefix = text.slice(start..pos).to_string();
    let Some(after_hash) = prefix.trim_start().strip_prefix('#') else {
        return false;
    };
    after_hash.trim() == "include" && can_open_after(text, pos)
}

fn is_between_empty_pair(text: &Rope, pos: usize, language: Option<&str>) -> bool {
    if pos == 0 || pos >= text.len_chars() {
        return false;
    }
    let prev = text.char(pos - 1);
    let next = text.char(pos);
    match (prev, next) {
        ('(', ')') | ('[', ']') | ('{', '}') | ('"', '"') | ('\'', '\'') => true,
        ('`', '`') => supports_backtick(language),
        ('<', '>') => matches!(language, Some("c" | "cpp")) && on_include_line(text, pos),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_core::{Document, EditKind};

    fn type_seq(initial: &str, cursor: usize, seq: &str, lang: Option<&str>) -> (String, usize) {
        let mut doc = Document::from_text(initial);
        doc.set_selection(Selection::point(cursor));
        for ch in seq.chars() {
            let typed = ch.to_string();
            if let Some(tx) = type_pair(doc.text(), doc.selection(), &typed, lang, None) {
                doc.apply(tx, EditKind::Other);
            } else {
                let tx = flux_core::edit::insert_text(doc.text(), doc.selection(), &typed);
                doc.apply(tx, EditKind::Insert);
            }
        }
        (doc.text().to_string(), doc.selection().primary().head)
    }

    #[test]
    fn bracket_and_quote_rules_by_next_char_and_string_parity() {
        // Brackets auto-close only before EOL, space, closing bracket, `; : , . = > <`,
        // or a quote when inside a string of that quote.
        for (src, pos, ch, expected) in [
            ("foo", 3, "(", "foo()"),
            ("foo ", 3, "(", "foo() "),
            ("foo)", 3, "(", "foo())"),
            ("foo;", 3, "[", "foo[];"),
            ("foo,", 3, "{", "foo{},"),
            ("foo:", 3, "(", "foo():"),
            ("foo.", 3, "(", "foo()."),
            ("foo=", 3, "(", "foo()="),
            ("foo>", 3, "(", "foo()>"),
            ("foo<", 3, "(", "foo()<"),
            ("\"abc\"", 0, "(", "(\"abc\""),
            ("\"abc\"", 4, "(", "\"abc()\""),
            ("\"a \\\"b\\\" \"", 9, "(", "\"a \\\"b\\\" ()\""),
            ("foo", 0, "(", "(foo"),
            ("(a)", 0, "(", "((a)"),
            // Opening quote uses the same next-char rule and never skips before another literal.
            ("\"abc\"", 0, "\"", "\"\"abc\""),
            ("\"a\" \"b\"", 4, "\"", "\"a\" \"\"b\""),
            ("\"abc\"", 4, "\"", "\"abc\""),
            ("word", 0, "\"", "\"word"),
            ("class=>", 6, "\"", "class=\"\">"),
        ] {
            let (out, _) = type_seq(src, pos, ch, Some("cpp"));
            assert_eq!(out, expected, "src={src:?} pos={pos} ch={ch:?}");
        }
    }

    #[test]
    fn language_typing_table_code_languages() {
        let cases: &[(&str, Option<&str>, &str, &str)] = &[
            (
                "rust lifetime",
                Some("rust"),
                "fn f<'a>(s: &'a str)",
                "fn f<'a>(s: &'a str)",
            ),
            (
                "rust static",
                Some("rust"),
                "const S: &'static str = \"ok\";",
                "const S: &'static str = \"ok\";",
            ),
            ("rust char", Some("rust"), "let c = 'x';", "let c = 'x';"),
            (
                "rust closure",
                Some("rust"),
                "v.map(|x| x + 1)",
                "v.map(|x| x + 1)",
            ),
            (
                "rust byte str",
                Some("rust"),
                "let b = b\"hi\";",
                "let b = b\"hi\";",
            ),
            (
                "ts template",
                Some("typescript"),
                "const s = `hi ${name}`;",
                "const s = `hi ${name}`;",
            ),
            (
                "ts object",
                Some("typescript"),
                "const o = {a: 1};",
                "const o = {a: 1};",
            ),
            (
                "ts array",
                Some("typescript"),
                "const a = [1, 2];",
                "const a = [1, 2];",
            ),
            (
                "tsx attr",
                Some("tsx"),
                "<div className=\"box\">",
                "<div className=\"box\">",
            ),
            ("py triple", Some("python"), "\"\"\"", "\"\"\""),
            (
                "py fstring",
                Some("python"),
                "f\"hi {name}\"",
                "f\"hi {name}\"",
            ),
            (
                "cpp include",
                Some("cpp"),
                "#include <vector>",
                "#include <vector>",
            ),
            ("cpp compare", Some("cpp"), "if (a < b)", "if (a < b)"),
            (
                "cpp digit sep",
                Some("cpp"),
                "int n = 1'000;",
                "int n = 1'000;",
            ),
        ];
        for &(label, lang, input, expected) in cases {
            let (out, _) = type_seq("", 0, input, lang);
            assert_eq!(out, expected, "case {label}");
        }
    }

    #[test]
    fn language_typing_table_markup_data_markdown_and_plain() {
        let cases: &[(&str, Option<&str>, &str, &str)] = &[
            (
                "html attr",
                Some("html"),
                "<div class=\"hero\">",
                "<div class=\"hero\">",
            ),
            (
                "json obj",
                Some("json"),
                "{\"k\": [\"v\"]}",
                "{\"k\": [\"v\"]}",
            ),
            ("yaml kv", Some("yaml"), "msg: \"ok\"", "msg: \"ok\""),
            (
                "yaml apostrophe",
                Some("yaml"),
                "note: don't",
                "note: don't",
            ),
            (
                "md ru apostrophe",
                Some("markdown"),
                "Жанна д'Арк",
                "Жанна д'Арк",
            ),
            (
                "md ru quotes",
                Some("markdown"),
                "Это \"пример\" текста",
                "Это \"пример\" текста",
            ),
            (
                "md inline code",
                Some("markdown"),
                "код `x` тут",
                "код `x` тут",
            ),
            ("md triple fence", Some("markdown"), "```cpp", "```cpp"),
            (
                "plain text",
                None,
                "hello (world) \"ok\" `raw",
                "hello (world) \"ok\" `raw",
            ),
        ];
        for &(label, lang, input, expected) in cases {
            let (out, _) = type_seq("", 0, input, lang);
            assert_eq!(out, expected, "case {label}");
        }
    }

    #[test]
    fn backtick_languages_multicursor_wrap_backspace_and_single_undo() {
        for lang in [
            "javascript",
            "typescript",
            "jsx",
            "tsx",
            "vue",
            "svelte",
            "astro",
            "go",
            "markdown",
        ] {
            let (out, caret) = type_seq("", 0, "`", Some(lang));
            assert_eq!(out, "``", "{lang}");
            assert_eq!(caret, 1, "{lang}");
        }
        for lang in ["rust", "cpp", "c", "python", "json", "yaml", "html"] {
            let (out, _) = type_seq("", 0, "`", Some(lang));
            assert_eq!(out, "`", "{lang}");
        }

        // Single undo removes both auto-inserted brackets at once.
        let mut doc = Document::from_text("foo");
        doc.set_selection(Selection::point(3));
        let tx = type_pair(doc.text(), doc.selection(), "(", Some("cpp"), None).unwrap();
        doc.apply(tx, EditKind::Other);
        assert_eq!(doc.text(), "foo()");
        doc.undo();
        assert_eq!(doc.text(), "foo");
        assert_eq!(doc.selection().primary(), Range::point(3));

        // Multi-cursor: both cursors open pairs, type, skip closers, and delete empty pairs.
        let mut doc = Document::from_text("a = \nb = ");
        doc.set_selection(Selection::new(vec![Range::point(4), Range::point(9)], 0));
        let tx = type_pair(doc.text(), doc.selection(), "[", Some("typescript"), None).unwrap();
        doc.apply(tx, EditKind::Other);
        assert_eq!(doc.text(), "a = []\nb = []");
        let del = delete_pair(doc.text(), doc.selection(), Some("typescript")).unwrap();
        doc.apply(del, EditKind::Delete);
        assert_eq!(doc.text(), "a = \nb = ");

        // Selection wrapping (including Markdown backtick).
        let mut rope = Rope::from_str("hello");
        let tx = type_pair(&rope, &Selection::single(0, 5), "`", Some("markdown"), None).unwrap();
        tx.changes.apply(&mut rope);
        assert_eq!(rope, "`hello`");
        assert_eq!(tx.selection.unwrap().primary(), Range::new(1, 6));
    }
}
