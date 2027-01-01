use crate::model::source::implementations::strings;
use crate::model::source::{Syntax, Token, TokenKind};

/// After these a `/` begins a regular expression, not a division.
const BEFORE_REGEX: &[&str] = &[
    "return", "typeof", "case", "in", "of", "do", "else", "void", "delete", "throw", "new",
    "await", "yield",
];

pub(in crate::model::source) fn tokens(text: &str, syntax: Syntax) -> Vec<Token> {
    let bytes = text.as_bytes();
    let mut tokens: Vec<Token> = Vec::with_capacity(bytes.len() / 5);
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    if bytes[at..].starts_with(b"#!") && bytes.get(at + 2) != Some(&b'[') {
        at = line_end(bytes, at);
    }
    while let Some(&byte) = bytes.get(at) {
        if byte <= b' ' {
            at += 1;
            continue;
        }
        if byte >= 0x80
            && let Some(space) = text[at..]
                .chars()
                .next()
                .filter(|char| char.is_whitespace())
        {
            at += space.len_utf8();
            continue;
        }
        if let Some(end) = comment(bytes, at, syntax) {
            at = end;
            continue;
        }
        let start = at;
        let (kind, end) = if is_word(byte, syntax) {
            let end = word_end(bytes, at, syntax);
            match prefixed(bytes, at, end, syntax) {
                Some((from, end, kind)) => {
                    at = from;
                    (kind, end)
                }
                None => (TokenKind::Word, end),
            }
        } else if syntax == Syntax::Rust && byte == b'\'' {
            match strings::rust_character(bytes, at) {
                Some(end) => (TokenKind::Text, end),
                // A lifetime says nothing here.
                None => {
                    at = word_end(bytes, at + 1, syntax);
                    continue;
                }
            }
        } else if syntax == Syntax::C && byte == b'#' && first_on_line(bytes, at) {
            (TokenKind::Directive, directive_end(bytes, at))
        } else if let Some(end) = string(bytes, at, syntax, text, &tokens) {
            (TokenKind::Text, end)
        } else {
            (TokenKind::Sign(byte), at + 1)
        };
        let start = start.max(at);
        tokens.push(Token {
            kind,
            start,
            end,
            close: 0,
        });
        at = end;
    }
    tokens
}

fn is_word(byte: u8, syntax: Syntax) -> bool {
    byte.is_ascii_alphanumeric()
        || byte == b'_'
        || byte >= 0x80
        || (byte == b'$' && syntax == Syntax::JavaScript)
}

fn word_end(bytes: &[u8], at: usize, syntax: Syntax) -> usize {
    let mut end = at;
    // `1'000'000`.
    let number = syntax == Syntax::C && bytes.get(at).is_some_and(u8::is_ascii_digit);
    while let Some(&byte) = bytes.get(end) {
        let inside = is_word(byte, syntax)
            || (number
                && byte == b'\''
                && bytes.get(end + 1).is_some_and(u8::is_ascii_alphanumeric));
        if !inside {
            break;
        }
        end += 1;
    }
    end
}

/// A string whose quote has letters before it (`br"…"`, `f'…'`): where it starts and ends. The
/// letters stay only where the string can't be told apart without them. A raw name (`r#fn`) is a
/// word with its sign.
fn prefixed(
    bytes: &[u8],
    at: usize,
    end: usize,
    syntax: Syntax,
) -> Option<(usize, usize, TokenKind)> {
    let prefix = &bytes[at..end];
    let quote = *bytes.get(end)?;
    if end - at > 3 || !matches!(quote, b'"' | b'\'' | b'#') {
        return None;
    }
    match syntax {
        Syntax::Rust if matches!(prefix, b"r" | b"br" | b"cr") => {
            if let Some(end) = strings::rust_raw(bytes, end) {
                return Some((at, end, TokenKind::Text));
            }
            let raw_name = prefix == b"r"
                && quote == b'#'
                && bytes
                    .get(end + 1)
                    .is_some_and(|byte| is_word(*byte, syntax));
            raw_name.then(|| (at, word_end(bytes, end + 1, syntax), TokenKind::Word))
        }
        Syntax::C if quote == b'"' && prefix.ends_with(b"R") => {
            strings::c_raw(bytes, end).map(|end| (at, end, TokenKind::Text))
        }
        Syntax::Python
            if quote != b'#' && prefix.iter().all(|letter| b"rbfutRBFUT".contains(letter)) =>
        {
            strings::python(bytes, end).map(|to| (end, to, TokenKind::Text))
        }
        _ => None,
    }
}

fn string(bytes: &[u8], at: usize, syntax: Syntax, text: &str, before: &[Token]) -> Option<usize> {
    match (bytes[at], syntax) {
        (b'"', Syntax::Rust) => Some(strings::quoted(bytes, at, true).unwrap_or(bytes.len())),
        (b'"' | b'\'', Syntax::Python) => strings::python(bytes, at),
        (b'"' | b'\'', _) => strings::quoted(bytes, at, false),
        (b'`', Syntax::JavaScript) => Some(strings::template(bytes, at)),
        (b'`', Syntax::Go) => {
            let end = bytes[at + 1..].iter().position(|byte| *byte == b'`');
            Some(end.map_or(bytes.len(), |end| at + end + 2))
        }
        (b'/', Syntax::JavaScript) if regex_may_start(text, before) => strings::regex(bytes, at),
        _ => None,
    }
}

fn regex_may_start(text: &str, before: &[Token]) -> bool {
    let Some(last) = before.last() else {
        return true;
    };
    match last.kind {
        TokenKind::Word => BEFORE_REGEX.contains(&&text[last.start..last.end]),
        TokenKind::Text | TokenKind::Directive => false,
        // `</div>` is no expression either.
        TokenKind::Sign(sign) => !matches!(sign, b')' | b']' | b'}' | b'<'),
    }
}

/// Where the comment that begins here ends.
fn comment(bytes: &[u8], at: usize, syntax: Syntax) -> Option<usize> {
    match (bytes[at], bytes.get(at + 1), syntax) {
        (b'#', _, Syntax::Python) => Some(line_end(bytes, at)),
        (_, _, Syntax::Python) => None,
        (b'/', Some(b'/'), _) => Some(line_end(bytes, at)),
        (b'/', Some(b'*'), _) => Some(block_end(bytes, at, syntax == Syntax::Rust)),
        _ => None,
    }
}

fn block_end(bytes: &[u8], at: usize, nested: bool) -> usize {
    let mut depth = 1;
    let mut end = at + 2;
    while end + 1 < bytes.len() {
        match (bytes[end], bytes[end + 1]) {
            (b'*', b'/') => {
                depth -= 1;
                end += 2;
                if depth == 0 {
                    return end;
                }
            }
            (b'/', b'*') if nested => {
                depth += 1;
                end += 2;
            }
            _ => end += 1,
        }
    }
    bytes.len()
}

fn line_end(bytes: &[u8], at: usize) -> usize {
    bytes[at..]
        .iter()
        .position(|byte| matches!(byte, b'\n' | b'\r'))
        .map_or(bytes.len(), |length| at + length)
}

/// A directive goes on after a line that ends with `\`.
fn directive_end(bytes: &[u8], at: usize) -> usize {
    let mut end = line_end(bytes, at);
    while end < bytes.len() && bytes[end - 1] == b'\\' {
        let next = if bytes[end..].starts_with(b"\r\n") {
            end + 2
        } else {
            end + 1
        };
        end = line_end(bytes, next);
        if end == next {
            break;
        }
    }
    end
}

fn first_on_line(bytes: &[u8], at: usize) -> bool {
    bytes[..at]
        .iter()
        .rev()
        .find(|byte| !matches!(byte, b' ' | b'\t'))
        .is_none_or(|byte| matches!(byte, b'\n' | b'\r'))
}
