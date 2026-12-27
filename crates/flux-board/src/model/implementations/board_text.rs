//! Bounded static search text. Never run the page or index script source, CSS or tag attributes.
use serde_json::Value;

use crate::Document;

pub(crate) const MAX_SEARCH_BYTES: usize = 16 * 1024;

pub(crate) fn search_text(document: &Document) -> String {
    let mut text = String::new();
    // Reserve room for data even when the static page is long.
    let limit = if document.data().is_null() {
        MAX_SEARCH_BYTES
    } else {
        MAX_SEARCH_BYTES / 2
    };
    append_html(&mut text, document.html(), limit);
    append_data(&mut text, document.data());
    text.truncate(text.trim_end().len());
    text
}

fn append_data(out: &mut String, data: &Value) {
    if out.len() >= MAX_SEARCH_BYTES {
        return;
    }
    space(out, MAX_SEARCH_BYTES);
    match data {
        Value::Null => (),
        Value::Array(values) => {
            for value in values {
                append_data(out, value);
                if out.len() >= MAX_SEARCH_BYTES {
                    break;
                }
            }
        }
        Value::Object(entries) => {
            for (key, value) in entries {
                if key.eq_ignore_ascii_case("script") || key.eq_ignore_ascii_case("style") {
                    continue;
                }
                space(out, MAX_SEARCH_BYTES);
                append_html(out, key, MAX_SEARCH_BYTES);
                append_data(out, value);
                if out.len() >= MAX_SEARCH_BYTES {
                    break;
                }
            }
        }
        Value::String(s) => append_html(out, s, MAX_SEARCH_BYTES),
        Value::Bool(_) | Value::Number(_) => append_html(out, &data.to_string(), MAX_SEARCH_BYTES),
    }
}

fn space(out: &mut String, limit: usize) {
    if !out.is_empty() && out.len() < limit && !out.ends_with(' ') {
        out.push(' ');
    }
}

fn append_html(out: &mut String, mut html: &str, limit: usize) {
    while !html.is_empty() && out.len() < limit {
        if let Some(comment) = html.strip_prefix("<!--") {
            let Some((_, rest)) = comment.split_once("-->") else {
                break;
            };
            html = rest;
            continue;
        }
        if let Some(tag) = html.strip_prefix('<')
            && tag.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
        {
            let Some((inside, rest)) = split_tag(tag) else {
                break;
            };
            html = rest;
            let name = inside
                .split(['/', ' ', '\t', '\r', '\n', '\x0c'])
                .next()
                .unwrap_or_default();
            if ["script", "style", "title", "template", "noscript", "iframe"]
                .iter()
                .any(|t| name.eq_ignore_ascii_case(t))
                || hidden_element(name, inside)
            {
                html = after_closing_tag(html, name);
            }
            space(out, limit);
            continue;
        }
        let Some((c, rest)) = next_char(html) else {
            break;
        };
        html = rest;
        if c.is_whitespace() || c.is_control() {
            space(out, limit);
        } else if out.len() + c.len_utf8() <= limit {
            out.push(c);
        } else {
            break;
        }
    }
}

/// Recognize the HTML hidden attribute outside quoted strings. Void elements never
/// have a closing tag, so skipping their contents would discard the rest of the page.
fn hidden_element(name: &str, tag: &str) -> bool {
    if name.is_empty()
        || !tag.contains(['h', 'H'])
        || [
            "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
            "source", "track", "wbr",
        ]
        .iter()
        .any(|t| name.eq_ignore_ascii_case(t))
    {
        return false;
    }
    let Some(mut attrs) = tag.strip_prefix(name) else {
        return false;
    };
    while !attrs.is_empty() {
        attrs = attrs.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        let end = attrs
            .find(|c: char| c == '=' || c.is_ascii_whitespace())
            .unwrap_or(attrs.len());
        let (key, tail) = attrs.split_at(end);
        if key.eq_ignore_ascii_case("hidden") {
            return true;
        }
        attrs = tail.trim_ascii_start();
        if let Some(value) = attrs.strip_prefix('=') {
            let value = value.trim_ascii_start();
            attrs = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => value
                    .strip_prefix(quote)
                    .and_then(|v| v.split_once(quote))
                    .map_or("", |(_, rest)| rest),
                _ => value
                    .split_once(|c: char| c.is_ascii_whitespace())
                    .map_or("", |(_, rest)| rest),
            };
        }
    }
    false
}

/// A quoted attribute can contain '>' or even an entire nested HTML document.
fn split_tag(tag: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    for (i, c) in tag.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None if c == '>' => return Some((tag.get(..i)?, tag.get(i + 1..)?)),
            _ => (),
        }
    }
    None
}

fn after_closing_tag<'a>(mut html: &'a str, name: &str) -> &'a str {
    while let Some((_, tail)) = html.split_once("</") {
        if tail
            .get(..name.len())
            .is_some_and(|end| end.eq_ignore_ascii_case(name))
            && let Some(suffix) = tail.get(name.len()..)
            && suffix.starts_with(|c: char| c == '>' || c == '/' || c.is_ascii_whitespace())
        {
            return split_tag(suffix).map_or("", |(_, rest)| rest);
        }
        html = tail;
    }
    ""
}

fn next_char(text: &str) -> Option<(char, &str)> {
    if let Some(tail) = text.strip_prefix('&')
        && let Some(end) = tail.bytes().take(12).position(|b| b == b';')
        && let Some(c) = entity(tail.get(..end)?)
    {
        return Some((c, tail.get(end + 1..)?));
    }
    let mut chars = text.chars();
    Some((chars.next()?, chars.as_str()))
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        "mdash" => Some('—'),
        "ndash" => Some('–'),
        _ => {
            let n = name.strip_prefix('#')?;
            let number = if let Some(hex) = n.strip_prefix(['x', 'X']) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                n.parse().ok()?
            };
            char::from_u32(number)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn search_ignores_scripts_styles_comments_and_attributes() {
        let doc = Document::new(
            r#"<head><title>ignore</title><style>body{}</style></head>
            <!-- abc --> <p data-val=">hide"> 4 &lt; 5 &amp; &#x1f680; </p>
            <SCRIPT>if (a < b) { const x = "</scripture>"; }</ScRiPt>
            <div class="item" HIDDEN>secret</div><input hidden>
            <div data-test="not hidden here">Выручка&nbsp;за &#50; дня</div><script>unterminated"#
                .into(),
            json!({"orders": ["Рубль", 42, true], "script":"hidden"}),
        )
        .unwrap();
        assert_eq!(
            search_text(&doc),
            "4 < 5 & 🚀 Выручка за 2 дня orders Рубль 42 true"
        );
    }

    #[test]
    fn bounds_both_sources_without_cutting_utf8() {
        let doc = Document::new("ю🌿".repeat(9000), json!(["данные", "🧶".repeat(8000)])).unwrap();
        let text = search_text(&doc);
        assert!(text.contains("данные"));
        assert!(text.len() <= MAX_SEARCH_BYTES);
    }
}
