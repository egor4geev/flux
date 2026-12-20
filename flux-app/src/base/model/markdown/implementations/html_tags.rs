//! Inline HTML: tags, entities.

use crate::base::model::markdown::{HtmlInline, Tag};

/// Parses an HTML tag at `start` (a `<`); `None` — not a tag (`a < b`, `Vec<T>` stays text only
/// when its name isn't HTML: see [`html_inline`]).
pub(crate) fn tag_at(chars: &[char], start: usize) -> Option<Tag> {
    if chars.get(start) != Some(&'<') {
        return None;
    }
    let mut i = start + 1;
    let closing = chars.get(i) == Some(&'/');
    if closing {
        i += 1;
    }
    let name_start = i;
    while chars.get(i).is_some_and(|c| c.is_ascii_alphanumeric()) {
        i += 1;
    }
    if i == name_start || !chars[name_start].is_ascii_alphabetic() {
        return None;
    }
    let name: String = chars[name_start..i]
        .iter()
        .collect::<String>()
        .to_ascii_lowercase();
    let mut attributes = Vec::new();
    loop {
        while chars.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        match chars.get(i)? {
            '>' => break,
            '/' if chars.get(i + 1) == Some(&'>') => {
                i += 1;
                break;
            }
            c if c.is_ascii_alphabetic() => {
                let key_start = i;
                while chars.get(i).is_some_and(|c| {
                    c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ':'
                }) {
                    i += 1;
                }
                let key: String = chars[key_start..i]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                while chars.get(i).is_some_and(|c| c.is_whitespace()) {
                    i += 1;
                }
                let mut value = String::new();
                if chars.get(i) == Some(&'=') {
                    i += 1;
                    while chars.get(i).is_some_and(|c| c.is_whitespace()) {
                        i += 1;
                    }
                    match chars.get(i)? {
                        quote @ ('"' | '\'') => {
                            let quote = *quote;
                            i += 1;
                            while *chars.get(i)? != quote {
                                value.push(chars[i]);
                                i += 1;
                            }
                            i += 1;
                        }
                        _ => {
                            while chars
                                .get(i)
                                .is_some_and(|c| !c.is_whitespace() && *c != '>')
                            {
                                value.push(chars[i]);
                                i += 1;
                            }
                        }
                    }
                }
                attributes.push((key, decode_entities(&value)));
            }
            _ => return None,
        }
    }
    Some(Tag {
        name,
        closing,
        attributes,
        end: i + 1,
    })
}

/// `&amp;` and the like in an attribute's value.
pub(in crate::base::model::markdown) fn decode_entities(value: &str) -> String {
    if !value.contains('&') {
        return value.to_string();
    }
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match (chars[i], entity(&chars, i)) {
            ('&', Some((decoded, next))) => {
                out.push(decoded);
                i = next;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The HTML elements a document's text may hold (`html_inline`): the rest of `<…>` stays text.
const INLINE_TAGS: &[&str] = &[
    "a", "abbr", "b", "bdi", "cite", "code", "del", "dfn", "em", "font", "i", "img", "ins", "kbd",
    "mark", "picture", "q", "s", "samp", "small", "source", "span", "strike", "strong", "sub",
    "sup", "tt", "u", "var", "wbr",
];

/// Elements without content (`<img …>`).
const VOID_TAGS: &[&str] = &["img", "source", "wbr"];

/// An inline HTML element at `start` the preview understands ([`INLINE_TAGS`]): written in lower
/// case and, unless it has no content, closed — so `Option<S>` and `a <b> c` stay text.
pub(in crate::base::model::markdown) fn html_inline(
    chars: &[char],
    start: usize,
) -> Option<HtmlInline> {
    let tag = tag_at(chars, start)?;
    let name_at = start + 1 + usize::from(tag.closing);
    let lowercase = chars[name_at..name_at + tag.name.chars().count()]
        .iter()
        .all(|c| !c.is_ascii_uppercase());
    if !lowercase || !INLINE_TAGS.contains(&tag.name.as_str()) {
        return None;
    }
    if tag.closing || VOID_TAGS.contains(&tag.name.as_str()) {
        return Some(HtmlInline { tag, close: None });
    }
    let close = closing_tag(chars, tag.end, &tag.name)?;
    Some(HtmlInline {
        tag,
        close: Some(close),
    })
}

/// The closing tag of `name` after `from` (nested ones of the same name skipped): where it starts
/// and where it ends.
fn closing_tag(chars: &[char], from: usize, name: &str) -> Option<(usize, usize)> {
    let mut depth = 0;
    let mut i = from;
    while i < chars.len() {
        if chars[i] == '<'
            && let Some(tag) = tag_at(chars, i)
        {
            if tag.name == name {
                if tag.closing {
                    if depth == 0 {
                        return Some((i, tag.end));
                    }
                    depth -= 1;
                } else {
                    depth += 1;
                }
            }
            i = tag.end;
            continue;
        }
        i += 1;
    }
    None
}

/// `&lt;`, `&gt;`, `&amp;`, `&quot;`, `&#39;`, `&nbsp;`, `&#NN;`, `&#xNN;`.
pub(crate) fn entity(chars: &[char], start: usize) -> Option<(char, usize)> {
    let end = start + chars[start..].iter().take(10).position(|&c| c == ';')?;
    let name: String = chars[start + 1..end].iter().collect();
    let decoded = match name.as_str() {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((decoded, end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_tags_parse_with_their_attributes() {
        let chars: Vec<char> = "<img src='a b.png' width=112 alt=\"Flux &amp; co\"/>"
            .chars()
            .collect();
        let tag = tag_at(&chars, 0).unwrap();
        assert_eq!(tag.name, "img");
        assert!(!tag.closing);
        assert_eq!(tag.attribute("src"), Some("a b.png"));
        assert_eq!(tag.attribute("width"), Some("112"));
        assert_eq!(tag.attribute("alt"), Some("Flux & co"));
        assert_eq!(tag.end, chars.len());
        let closing: Vec<char> = "</div>".chars().collect();
        assert!(tag_at(&closing, 0).unwrap().closing);
        let not_a_tag: Vec<char> = "a < b".chars().collect();
        assert_eq!(tag_at(&not_a_tag, 2), None);
    }
}
