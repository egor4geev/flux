//! Inline text: emphasis, code spans, links, autolinks, breaks, strike-through, marker, colors.

use std::ops::Range;

use crate::model::markdown::{InlineIndex, Span, SpanStyle, entity, html_inline};

/// Maximum nesting depth for recursive inline formatting (`:color[…]`, `==…==`, `~~…~~`, emphasis,
/// links, inline HTML). Deeper nesting stays literal text so pathological input cannot overflow
/// the call stack or hang.
pub(in crate::model::markdown) const MAX_INLINE_DEPTH: usize = 32;

// --- Inline markup ---

/// Inline markup: `code`, **bold**, *italic*, links (`[text](url)`, `<url>`), backslash escapes,
/// and a few HTML entities.
pub fn parse_inline(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let index = InlineIndex::new(&chars);
    let mut spans = Vec::new();
    inline_range(
        &chars,
        0..chars.len(),
        &index,
        SpanStyle::default(),
        &mut spans,
        false,
        0,
    );
    spans
}

/// As [`parse_inline`], for a document (the Markdown preview, part 10.4): also the inline HTML
/// of READMEs — `<kbd>`, `<b>` / `<strong>`, `<i>` / `<em>`, `<code>`, `<s>` / `<del>`, `<a
/// href>`, an `<img>` as its `alt` — and `~~strikethrough~~`. Other tags of a known kind are
/// dropped with their text kept; anything else (`Vec<T>`) stays text.
pub fn parse_inline_document(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let index = InlineIndex::new(&chars);
    let mut spans = Vec::new();
    inline_range(
        &chars,
        0..chars.len(),
        &index,
        SpanStyle::default(),
        &mut spans,
        true,
        0,
    );
    spans
}

#[allow(clippy::too_many_arguments)]
pub(in crate::model::markdown) fn inline_range(
    chars: &[char],
    range: Range<usize>,
    index: &InlineIndex,
    style: SpanStyle,
    spans: &mut Vec<Span>,
    document: bool,
    depth: usize,
) {
    let limit = range.end;
    if depth >= MAX_INLINE_DEPTH {
        let mut literal: String = chars[range].iter().collect();
        push_span(spans, &mut literal, style);
        return;
    }
    let mut text = String::new();
    let mut no_emph = [false; 6];
    let mut i = range.start;
    while i < limit {
        let c = chars[i];
        match c {
            '\\' if i + 1 < limit && chars[i + 1].is_ascii_punctuation() => {
                text.push(chars[i + 1]);
                i += 2;
            }
            '`' => i = parse_code_span(chars, i, limit, index, style, spans, &mut text),
            '~' => {
                i = parse_delim_span(
                    chars, i, limit, '~', index, style, spans, &mut text, document, depth,
                )
            }
            '=' => {
                i = parse_delim_span(
                    chars, i, limit, '=', index, style, spans, &mut text, document, depth,
                )
            }
            ':' => {
                i = parse_color_span(
                    chars, i, limit, index, style, spans, &mut text, document, depth,
                )
            }
            '!' if document && i + 1 < limit && chars[i + 1] == '[' => {
                match index.link_at(chars, i + 1, limit) {
                    Some((label, next)) => {
                        let alt: String = chars[label].iter().collect();
                        text.push_str(alt.trim());
                        i = next;
                    }
                    None => {
                        text.push('!');
                        i += 1;
                    }
                }
            }
            '*' | '_' => {
                i = parse_emphasis(
                    chars,
                    i,
                    limit,
                    index,
                    &mut no_emph,
                    style,
                    spans,
                    &mut text,
                    document,
                    depth,
                )
            }
            '[' => {
                i = parse_link_span(
                    chars, i, limit, index, style, spans, &mut text, document, depth,
                )
            }
            '<' => {
                i = parse_angle_span(
                    chars, i, limit, index, style, spans, &mut text, document, depth,
                )
            }
            '&' => match entity(&chars[..limit], i) {
                Some((decoded, next)) => {
                    text.push(decoded);
                    i = next;
                }
                None => {
                    text.push('&');
                    i += 1;
                }
            },
            _ => {
                text.push(c);
                i += 1;
            }
        }
    }
    push_span(spans, &mut text, style);
}

#[allow(clippy::too_many_arguments)]
fn parse_color_span(
    chars: &[char],
    i: usize,
    limit: usize,
    index: &InlineIndex,
    style: SpanStyle,
    spans: &mut Vec<Span>,
    text: &mut String,
    document: bool,
    depth: usize,
) -> usize {
    match index.color_span_at(chars, i, limit) {
        Some((role, inner, next)) => {
            push_span(spans, text, style);
            let tinted = SpanStyle {
                color: Some(role),
                ..style
            };
            inline_range(chars, inner, index, tinted, spans, document, depth + 1);
            next
        }
        None => {
            text.push(':');
            i + 1
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_delim_span(
    chars: &[char],
    i: usize,
    limit: usize,
    delim: char,
    index: &InlineIndex,
    style: SpanStyle,
    spans: &mut Vec<Span>,
    text: &mut String,
    document: bool,
    depth: usize,
) -> usize {
    let run = run_length_in(chars, i, limit, delim);
    if run == 2 {
        let matched = match delim {
            '~' => index.strike_end(chars, i, limit),
            '=' => index.marker_end(chars, i, limit),
            _ => None,
        };
        if let Some(end) = matched {
            push_span(spans, text, style);
            let inner = match delim {
                '~' => SpanStyle {
                    strike: true,
                    ..style
                },
                _ => SpanStyle {
                    mark: true,
                    ..style
                },
            };
            inline_range(chars, i + 2..end, index, inner, spans, document, depth + 1);
            return end + 2;
        }
    }
    text.extend(std::iter::repeat_n(delim, run));
    i + run
}

fn parse_code_span(
    chars: &[char],
    i: usize,
    limit: usize,
    index: &InlineIndex,
    style: SpanStyle,
    spans: &mut Vec<Span>,
    text: &mut String,
) -> usize {
    let run = run_length_in(chars, i, limit, '`');
    match index.find_backticks(i + run, run, limit) {
        Some(end) => {
            push_span(spans, text, style);
            let code: String = chars[i + run..end]
                .iter()
                .map(|&c| if c == '\n' { ' ' } else { c })
                .collect();
            // One space on both sides is padding: `` ` a ` `` is "a".
            let padded = code
                .strip_prefix(' ')
                .and_then(|code| code.strip_suffix(' '))
                .filter(|inner| !inner.trim().is_empty())
                .map(str::to_string);
            spans.push(Span {
                text: padded.unwrap_or(code),
                style: SpanStyle {
                    code: true,
                    ..style
                },
                target: None,
            });
            end + run
        }
        None => {
            text.extend(std::iter::repeat_n('`', run));
            i + run
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_emphasis(
    chars: &[char],
    i: usize,
    limit: usize,
    index: &InlineIndex,
    no_emph: &mut [bool; 6],
    style: SpanStyle,
    spans: &mut Vec<Span>,
    text: &mut String,
    document: bool,
    depth: usize,
) -> usize {
    let c = chars[i];
    let all = run_length_in(chars, i, limit, c);
    let run = all.min(3);
    let slot = usize::from(c == '_') * 3 + (run - 1);
    if !no_emph[slot] && emphasis_opens(chars, i, run, limit) {
        match emphasis_end(chars, i, run, limit, index) {
            Some(end) => {
                push_span(spans, text, style);
                let inner = SpanStyle {
                    bold: style.bold || run >= 2,
                    italic: style.italic || run != 2,
                    ..style
                };
                inline_range(
                    chars,
                    i + run..end,
                    index,
                    inner,
                    spans,
                    document,
                    depth + 1,
                );
                return end + run;
            }
            None => no_emph[slot] = true,
        }
    }
    text.extend(std::iter::repeat_n(c, all));
    i + all
}

#[allow(clippy::too_many_arguments)]
fn parse_link_span(
    chars: &[char],
    i: usize,
    limit: usize,
    index: &InlineIndex,
    style: SpanStyle,
    spans: &mut Vec<Span>,
    text: &mut String,
    document: bool,
    depth: usize,
) -> usize {
    match index.link_at(chars, i, limit) {
        Some((label, next)) => {
            push_span(spans, text, style);
            // The label's own spans, with the target: two links in a row don't merge.
            let mut label_spans = Vec::new();
            inline_range(
                chars,
                label.clone(),
                index,
                SpanStyle {
                    link: true,
                    ..style
                },
                &mut label_spans,
                document,
                depth + 1,
            );
            let target = link_target(chars, label.end, next);
            for span in &mut label_spans {
                span.target = target.clone();
            }
            spans.extend(label_spans);
            next
        }
        None => {
            text.push('[');
            i + 1
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_angle_span(
    chars: &[char],
    i: usize,
    limit: usize,
    index: &InlineIndex,
    style: SpanStyle,
    spans: &mut Vec<Span>,
    text: &mut String,
    document: bool,
    depth: usize,
) -> usize {
    if let Some((url, next)) = autolink(chars, i, limit) {
        push_span(spans, text, style);
        let url: String = chars[url].iter().collect();
        spans.push(Span {
            text: url.clone(),
            style: SpanStyle {
                link: true,
                ..style
            },
            target: Some(url),
        });
        return next;
    }
    if let Some(next) = html_break(chars, i, limit) {
        text.push('\n');
        return next;
    }
    if let Some(html) = document.then(|| html_inline(&chars[..limit], i)).flatten() {
        push_span(spans, text, style);
        return html.apply(chars, index, style, spans, text, depth);
    }
    text.push('<');
    i + 1
}

fn push_span(spans: &mut Vec<Span>, text: &mut String, style: SpanStyle) {
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last) if last.style == style && last.target.is_none() => last.text.push_str(text),
        _ => spans.push(Span {
            text: text.clone(),
            style,
            target: None,
        }),
    }
    text.clear();
}

/// The target of a link whose label ends at `close` (its `]`) and which ends at `next`: what is in
/// `(…)` — without a title (`"…"`) and `<…>` — or nothing for `[text][ref]` and `[`code`]`.
pub fn link_target(chars: &[char], close: usize, next: usize) -> Option<String> {
    if chars.get(close + 1) != Some(&'(') || next < close + 3 {
        return None;
    }
    let inner: String = chars[close + 2..next - 1].iter().collect();
    let inner = inner.trim();
    let target = inner.split_whitespace().next().unwrap_or("");
    let target = target.trim_start_matches('<').trim_end_matches('>');
    (!target.is_empty()).then(|| target.to_string())
}

pub fn run_length(chars: &[char], start: usize, c: char) -> usize {
    chars[start..].iter().take_while(|&&x| x == c).count()
}

pub(in crate::model::markdown) fn run_length_in(
    chars: &[char],
    start: usize,
    limit: usize,
    c: char,
) -> usize {
    chars[start..limit].iter().take_while(|&&x| x == c).count()
}

/// Whether `run` (1–3) emphasis delimiters at `start` can open emphasis within `limit`.
fn emphasis_opens(chars: &[char], start: usize, run: usize, limit: usize) -> bool {
    let c = chars[start];
    let is_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let before = start.checked_sub(1).map(|i| &chars[i]);
    let after = (start + run < limit).then(|| &chars[start + run]);
    after.is_some_and(|a| !a.is_whitespace()) && (c == '*' || !is_word(before))
}

/// Emphasis opened by `run` (1–3) delimiters at `start`: the start of the matching closing run
/// within `limit`. `_` doesn't work inside words (`snake_case`); code spans are skipped via `index`.
fn emphasis_end(
    chars: &[char],
    start: usize,
    run: usize,
    limit: usize,
    index: &InlineIndex,
) -> Option<usize> {
    let c = chars[start];
    let is_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut i = start + run;
    while i < limit {
        match chars[i] {
            '`' => {
                let len = run_length_in(chars, i, limit, '`');
                i = index
                    .find_backticks(i + len, len, limit)
                    .map_or(i + len, |end| end + len);
            }
            '\\' => i += 2,
            x if x == c => {
                let len = run_length_in(chars, i, limit, c);
                let before = chars.get(i.wrapping_sub(1));
                let after = (i + len < limit).then(|| &chars[i + len]);
                let closes = i > start + run
                    && before.is_some_and(|b| !b.is_whitespace())
                    && (c == '*' || !is_word(after));
                if closes && len >= run {
                    return Some(i);
                }
                i += len;
            }
            _ => i += 1,
        }
    }
    None
}

/// `[text](target)` or `[text][ref]`: the range of the text and where the link ends. A lone
/// `[text]` counts as a link only around code (`` [`Vec`] ``, a rustdoc intra-doc link); other
/// brackets stay text.
pub fn link(chars: &[char], start: usize) -> Option<(std::ops::Range<usize>, usize)> {
    InlineIndex::new(chars).link_at(chars, start, chars.len())
}

/// `<https://…>`: the URL range and where it ends. Stops immediately on whitespace or `<` so
/// sequences of unclosed `<` stay O(N).
fn autolink(chars: &[char], start: usize, limit: usize) -> Option<(std::ops::Range<usize>, usize)> {
    let mut end = None;
    for (offset, &c) in chars[start + 1..limit].iter().enumerate() {
        if c == '>' {
            end = Some(start + 1 + offset);
            break;
        }
        if c.is_whitespace() || c == '<' {
            return None;
        }
    }
    let end = end?;
    let inner: String = chars[start + 1..end].iter().collect();
    let scheme = inner.split_once(':')?.0;
    let valid = !scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+');
    valid.then_some((start + 1..end, end + 1))
}

/// `<br>`, `<br/>`, `<br />`: where the tag ends.
fn html_break(chars: &[char], start: usize, limit: usize) -> Option<usize> {
    let end = start + chars[start..limit].iter().take(8).position(|&c| c == '>')?;
    let tag: String = chars[start + 1..end]
        .iter()
        .filter(|c| !c.is_whitespace())
        .collect();
    matches!(tag.to_ascii_lowercase().as_str(), "br" | "br/").then_some(end + 1)
}

/// A target the browser opens.
pub fn is_web_link(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

/// Parses a local `file://` URL (including percent-encoded UTF-8 paths and `#L10` / `#L10-L20`
/// line anchors) into a filesystem path and optional 0-based line number. Rejects remote hosts.
pub fn parse_file_link(target: &str) -> Option<(std::path::PathBuf, Option<usize>)> {
    let prefix = target.get(..7)?;
    if !prefix.eq_ignore_ascii_case("file://") {
        return None;
    }
    let rest = &target[7..];
    let path_and_frag = if rest.starts_with('/') {
        rest
    } else if rest
        .get(..10)
        .is_some_and(|s| s.eq_ignore_ascii_case("localhost/"))
    {
        &rest[9..]
    } else {
        return None;
    };
    let (before_frag, frag) = match path_and_frag.split_once('#') {
        Some((path, frag)) => (path, Some(frag)),
        None => (path_and_frag, None),
    };
    let raw_path = before_frag.split_once('?').map_or(before_frag, |(p, _)| p);
    let decoded = percent_decode_utf8(raw_path)?;
    // A second separator after decoding could turn a local link into a UNC path.
    if decoded.starts_with("//") || decoded.starts_with("/\\") || decoded.contains('\0') {
        return None;
    }
    let path = strip_windows_leading_slash(&decoded);
    let line = frag.and_then(parse_line_fragment);
    Some((std::path::PathBuf::from(path), line))
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_digit(bytes[i + 1]), hex_digit(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn strip_windows_leading_slash(path: &str) -> &str {
    let bytes = path.as_bytes();
    if bytes.len() >= 4
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && (bytes[3] == b'/' || bytes[3] == b'\\')
    {
        &path[1..]
    } else {
        path
    }
}

fn parse_line_fragment(frag: &str) -> Option<usize> {
    let trimmed = frag.trim();
    let rest = trimmed
        .strip_prefix('L')
        .or_else(|| trimmed.strip_prefix('l'))
        .unwrap_or(trimmed);
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let one_based = digits.parse::<usize>().ok()?;
    one_based.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::markdown::{TextColor, parse};

    fn joined(spans: &[Span]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn browser_targets_ignore_scheme_case() {
        assert!(is_web_link("HTTPS://example.org"));
        assert!(is_web_link("mailto:a@example.org"));
        assert!(!is_web_link("docs/readme.md"));
        assert!(!is_web_link("file:///Users/demo/notes.md"));
    }

    #[test]
    fn file_links_reject_nonlocal_hosts_and_encoded_network_paths() {
        for uri in [
            "file://aсервер/a.txt",
            "file:////server/share/file.txt",
            "file:///%2Fserver/share/file.txt",
            "file://localhost/%5Cserver/share/file.txt",
        ] {
            assert_eq!(parse_file_link(uri), None, "{uri}");
        }
        assert!(parse_file_link("file:///tmp/отчёт.md").is_some());
    }

    #[test]
    fn file_links_and_bold_code_markdown_parse_cleanly() {
        assert_eq!(
            parse_file_link("file:///Users/demo/Manual%20Check.md"),
            Some((
                std::path::PathBuf::from("/Users/demo/Manual Check.md"),
                None
            ))
        );
        assert_eq!(
            parse_file_link("file:///Users/demo/notes.md#L10-L20"),
            Some((std::path::PathBuf::from("/Users/demo/notes.md"), Some(9)))
        );
        assert_eq!(
            parse_file_link("file:///C:/repo/src/lib.rs#L4"),
            Some((std::path::PathBuf::from("C:/repo/src/lib.rs"), Some(3)))
        );
        assert_eq!(
            parse_file_link("file://localhost/tmp/a.txt"),
            Some((std::path::PathBuf::from("/tmp/a.txt"), None))
        );
        assert_eq!(parse_file_link("file://evil.example/share/a.txt"), None);
        assert_eq!(parse_file_link("https://example.org"), None);

        let sample = concat!(
            "### 3. Финальные проверки и документация\n\n",
            "- **`checks.sh flux` — `ALL OK`:** `fmt` ok, **2720 passed**\n",
            "- Обновлён [Journal.md](file:///Users/demo/Journal.md) (`StandalonePage`).\n",
            "- **Не проверено:** Windows / `WebView2` (в [Manual Check.md](file:///Users/demo/Manual%20Check.md)).",
        );
        let blocks = crate::model::markdown::parse_with_breaks(sample);
        assert_eq!(blocks.len(), 4);
        assert!(matches!(
            &blocks[0],
            crate::model::markdown::Block::Heading { level: 3, .. }
        ));
        let crate::model::markdown::Block::Item { spans, .. } = &blocks[1] else {
            panic!("{blocks:#?}");
        };
        assert!(
            spans
                .iter()
                .any(|s| s.text == "checks.sh flux" && s.style.bold && s.style.code)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "ALL OK" && s.style.bold && s.style.code)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "2720 passed" && s.style.bold && !s.style.code)
        );
        let crate::model::markdown::Block::Item {
            spans: link_spans, ..
        } = &blocks[3]
        else {
            panic!("{blocks:#?}");
        };
        assert!(link_spans.iter().any(|s| {
            s.text == "Manual Check.md"
                && s.style.link
                && s.target.as_deref() == Some("file:///Users/demo/Manual%20Check.md")
        }));
    }

    #[test]
    fn marker_preserves_code_and_markdown_comparisons() {
        let untouched = [
            "a == b",
            "a == b && c == d",
            "if x==0 and y==1",
            "status==200, ok==true",
            "a === b and c === d",
            "===foo== and ==foo===",
            "a !== b && c !== d",
            "a ==> b ==> c",
            "a <== b <== c",
            "==unclosed and x==1",
            "\\==escaped==",
            "`a == b` and `==raw==`",
            "[docs](https://example.com/==id==)",
        ];
        for sample in untouched {
            let spans = parse_inline(sample);
            assert!(
                spans.iter().all(|s| !s.style.mark),
                "unexpected marker in {sample:?}: {spans:#?}"
            );
        }
        assert_eq!(
            joined(&parse_inline("if x==0 and y==1")),
            "if x==0 and y==1"
        );
        assert_eq!(
            joined(&parse_inline("===foo== and ==foo===")),
            "===foo== and ==foo==="
        );
        assert_eq!(
            joined(&parse_inline("==unclosed and x==1")),
            "==unclosed and x==1"
        );

        let mixed = parse_inline(
            "x==1 and ==important== (==ok==) ==a == b== **==bold==** :green[==tinted==] ==web==-server",
        );
        let marked: Vec<&str> = mixed
            .iter()
            .filter(|s| s.style.mark)
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(
            marked,
            vec!["important", "ok", "a == b", "bold", "tinted", "web"]
        );
        assert!(joined(&mixed).starts_with("x==1 and important"));
    }

    #[test]
    fn deep_nesting_does_not_overflow_or_hang_in_chat_parsing() {
        use std::time::Instant;
        let handle = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(|| {
                let start = Instant::now();
                let nested_colors = format!("{}ok{}", ":green[".repeat(5_000), "]".repeat(5_000));
                let spans = parse_inline(&nested_colors);
                assert!(spans.iter().any(|s| s.text.contains("ok")));
                assert!(spans.iter().any(|s| s.style.color.is_some()));

                let blocks = parse(&nested_colors);
                assert_eq!(blocks.len(), 1);

                let nested_html = format!("{}ok{}", "<b>".repeat(2_000), "</b>".repeat(2_000));
                let doc_spans = parse_inline_document(&nested_html);
                assert!(doc_spans.iter().any(|s| s.text.contains("ok")));

                let mut nested_callouts = String::new();
                for level in 0..80 {
                    nested_callouts.push_str(&"> ".repeat(level + 1));
                    nested_callouts.push_str("[!note] L\n");
                }
                let callout_blocks = parse(&nested_callouts);
                assert!(!callout_blocks.is_empty());
                assert!(
                    start.elapsed().as_secs() < 2,
                    "deep nesting took {:?}",
                    start.elapsed()
                );
            })
            .unwrap();
        handle.join().unwrap();
    }

    #[test]
    fn long_unclosed_markers_stay_linear_and_literal() {
        use std::time::Instant;
        let start = Instant::now();

        let unclosed_colors = ":green[".repeat(10_000);
        let spans = parse_inline(&unclosed_colors);
        assert_eq!(joined(&spans), unclosed_colors);
        assert!(spans.iter().all(|s| s.style.color.is_none()));

        let tail_closed = format!("{unclosed_colors}tail]");
        let tail_spans = parse_inline(&tail_closed);
        assert!(
            tail_spans
                .iter()
                .any(|s| s.text == "tail" && s.style.color == Some(TextColor::Green))
        );

        for unclosed in [
            "==word ".repeat(10_000),
            "~~word ".repeat(10_000),
            "*word ".repeat(10_000),
            "[link](".repeat(10_000),
            "<".repeat(10_000),
        ] {
            let spans = parse_inline(&unclosed);
            assert_eq!(joined(&spans), unclosed);
        }
        assert!(
            start.elapsed().as_secs() < 2,
            "unclosed markers took {:?}",
            start.elapsed()
        );
    }
}
