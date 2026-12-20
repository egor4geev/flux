//! Inline text: emphasis, code spans, links, autolinks, breaks, strike-through.

use crate::base::model::markdown::{Span, SpanStyle, entity, html_inline};

// --- Inline markup ---

/// Inline markup: `code`, **bold**, *italic*, links (`[text](url)`, `<url>`), backslash escapes,
/// and a few HTML entities.
pub fn parse_inline(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = Vec::new();
    inline(&chars, SpanStyle::default(), &mut spans, false);
    spans
}

/// As [`parse_inline`], for a document (the Markdown preview, part 10.4): also the inline HTML
/// of READMEs — `<kbd>`, `<b>` / `<strong>`, `<i>` / `<em>`, `<code>`, `<s>` / `<del>`, `<a
/// href>`, an `<img>` as its `alt` — and `~~strikethrough~~`. Other tags of a known kind are
/// dropped with their text kept; anything else (`Vec<T>`) stays text.
pub fn parse_inline_document(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = Vec::new();
    inline(&chars, SpanStyle::default(), &mut spans, true);
    spans
}

pub(crate) fn inline(chars: &[char], style: SpanStyle, spans: &mut Vec<Span>, document: bool) {
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if chars.get(i + 1).is_some_and(char::is_ascii_punctuation) => {
                text.push(chars[i + 1]);
                i += 2;
            }
            '`' => {
                let run = run_length(chars, i, '`');
                match find_backticks(chars, i + run, run) {
                    Some(end) => {
                        push_span(spans, &mut text, style);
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
                        let code = padded.unwrap_or(code);
                        spans.push(Span {
                            text: code,
                            style: SpanStyle {
                                code: true,
                                ..style
                            },
                            target: None,
                        });
                        i = end + run;
                    }
                    None => {
                        text.extend(std::iter::repeat_n('`', run));
                        i += run;
                    }
                }
            }
            '~' if document && run_length(chars, i, '~') == 2 => match strike_end(chars, i + 2) {
                Some(end) => {
                    push_span(spans, &mut text, style);
                    let inner = SpanStyle {
                        strike: true,
                        ..style
                    };
                    inline(&chars[i + 2..end], inner, spans, document);
                    i = end + 2;
                }
                None => {
                    text.push_str("~~");
                    i += 2;
                }
            },
            // An image inside text (`![alt](src)`) reads as its description; the preview shows the
            // images that stand alone as pictures.
            '!' if document && chars.get(i + 1) == Some(&'[') => match link(chars, i + 1) {
                Some((label, next)) => {
                    let alt: String = chars[label].iter().collect();
                    text.push_str(alt.trim());
                    i = next;
                }
                None => {
                    text.push('!');
                    i += 1;
                }
            },
            '*' | '_' => {
                let run = run_length(chars, i, c).min(3);
                match emphasis_end(chars, i, run) {
                    Some(end) => {
                        push_span(spans, &mut text, style);
                        let inner = SpanStyle {
                            bold: style.bold || run >= 2,
                            italic: style.italic || run != 2,
                            ..style
                        };
                        inline(&chars[i + run..end], inner, spans, document);
                        i = end + run;
                    }
                    None => {
                        let all = run_length(chars, i, c);
                        text.extend(std::iter::repeat_n(c, all));
                        i += all;
                    }
                }
            }
            '[' => match link(chars, i) {
                Some((label, next)) => {
                    push_span(spans, &mut text, style);
                    // The label's own spans, with the target: two links in a row don't merge.
                    let mut label_spans = Vec::new();
                    inline(
                        &chars[label.clone()],
                        SpanStyle {
                            link: true,
                            ..style
                        },
                        &mut label_spans,
                        document,
                    );
                    let target = link_target(chars, label.end, next);
                    for span in &mut label_spans {
                        span.target = target.clone();
                    }
                    spans.extend(label_spans);
                    i = next;
                }
                None => {
                    text.push('[');
                    i += 1;
                }
            },
            '<' => match autolink(chars, i) {
                Some((url, next)) => {
                    push_span(spans, &mut text, style);
                    let url: String = chars[url].iter().collect();
                    spans.push(Span {
                        text: url.clone(),
                        style: SpanStyle {
                            link: true,
                            ..style
                        },
                        target: Some(url),
                    });
                    i = next;
                }
                None => match html_break(chars, i) {
                    Some(next) => {
                        text.push('\n');
                        i = next;
                    }
                    None => match document.then(|| html_inline(chars, i)).flatten() {
                        Some(html) => {
                            push_span(spans, &mut text, style);
                            i = html.apply(chars, style, spans, &mut text);
                        }
                        None => {
                            text.push('<');
                            i += 1;
                        }
                    },
                },
            },
            '&' => match entity(chars, i) {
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
pub(crate) fn link_target(chars: &[char], close: usize, next: usize) -> Option<String> {
    if chars.get(close + 1) != Some(&'(') || next < close + 3 {
        return None;
    }
    let inner: String = chars[close + 2..next - 1].iter().collect();
    let inner = inner.trim();
    let target = inner.split_whitespace().next().unwrap_or("");
    let target = target.trim_start_matches('<').trim_end_matches('>');
    (!target.is_empty()).then(|| target.to_string())
}

pub(crate) fn run_length(chars: &[char], start: usize, c: char) -> usize {
    chars[start..].iter().take_while(|&&x| x == c).count()
}

/// The start of the closing backtick run of exactly `len` backticks.
fn find_backticks(chars: &[char], from: usize, len: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] == '`' {
            let run = run_length(chars, i, '`');
            if run == len {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

/// Emphasis opened by `run` (1–3) delimiters at `start`: the start of the matching closing run.
/// `_` doesn't work inside words (`snake_case`); a delimiter next to a space doesn't open or
/// close; code spans are skipped while looking.
fn emphasis_end(chars: &[char], start: usize, run: usize) -> Option<usize> {
    let c = chars[start];
    let is_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let before = start.checked_sub(1).map(|i| &chars[i]);
    let after = chars.get(start + run);
    let opens = after.is_some_and(|a| !a.is_whitespace()) && (c == '*' || !is_word(before));
    if !opens {
        return None;
    }
    let mut i = start + run;
    while i < chars.len() {
        match chars[i] {
            '`' => {
                let len = run_length(chars, i, '`');
                i = find_backticks(chars, i + len, len).map_or(i + len, |end| end + len);
            }
            '\\' => i += 2,
            x if x == c => {
                let len = run_length(chars, i, c);
                let before = chars.get(i.wrapping_sub(1));
                let after = chars.get(i + len);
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
pub(crate) fn link(chars: &[char], start: usize) -> Option<(std::ops::Range<usize>, usize)> {
    let mut depth = 0;
    let mut i = start;
    let close = loop {
        match *chars.get(i)? {
            '\\' => i += 1,
            '`' => {
                let len = run_length(chars, i, '`');
                i = find_backticks(chars, i + len, len).map_or(i, |end| end + len - 1);
            }
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    break i;
                }
            }
            '\n' if depth == 1 && i > start && chars[i - 1] == '\n' => return None,
            _ => {}
        }
        i += 1;
    };
    let label = start + 1..close;
    match chars.get(close + 1).copied() {
        Some('(') => {
            let mut depth = 0;
            let mut j = close + 1;
            loop {
                match *chars.get(j)? {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some((label, j + 1));
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        }
        Some('[') => {
            let end = chars[close + 2..].iter().position(|&c| c == ']')?;
            Some((label, close + 2 + end + 1))
        }
        _ => {
            let inner = &chars[label.clone()];
            let code = inner.first() == Some(&'`') && inner.last() == Some(&'`');
            code.then_some((label, close + 1))
        }
    }
}

/// `<https://…>`: the URL range and where it ends.
fn autolink(chars: &[char], start: usize) -> Option<(std::ops::Range<usize>, usize)> {
    let end = start + chars[start..].iter().position(|&c| c == '>')?;
    let inner: String = chars[start + 1..end].iter().collect();
    let scheme = inner.split_once(':')?.0;
    let valid = !scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+')
        && !inner.contains(char::is_whitespace);
    valid.then_some((start + 1..end, end + 1))
}

/// `<br>`, `<br/>`, `<br />`: where the tag ends.
fn html_break(chars: &[char], start: usize) -> Option<usize> {
    let end = start + chars[start..].iter().take(8).position(|&c| c == '>')?;
    let tag: String = chars[start + 1..end]
        .iter()
        .filter(|c| !c.is_whitespace())
        .collect();
    matches!(tag.to_ascii_lowercase().as_str(), "br" | "br/").then_some(end + 1)
}

/// The start of the `~~` closing a strikethrough opened before `from`.
fn strike_end(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 1 < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '`' => {
                let len = run_length(chars, i, '`');
                i = find_backticks(chars, i + len, len).map_or(i + len, |end| end + len);
            }
            '~' if chars[i + 1] == '~' && i > from => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// A target the browser opens.
pub(crate) fn is_web_link(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_targets_ignore_scheme_case() {
        assert!(is_web_link("HTTPS://example.org"));
        assert!(is_web_link("mailto:a@example.org"));
        assert!(!is_web_link("docs/readme.md"));
    }
}
