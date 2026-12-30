//! Where strings end. None: what begins here isn't one, or its line ends before it does.

/// A regular expression longer than this is no expression: a `/` of something else.
const MAX_REGEX: usize = 2000;

/// From one quote to the same one that has no `\` before it.
pub(in crate::model::source) fn quoted(bytes: &[u8], at: usize, many_lines: bool) -> Option<usize> {
    let quote = bytes[at];
    let mut end = at + 1;
    while let Some(&byte) = bytes.get(end) {
        match byte {
            b'\\' => end += 2,
            b'\n' if !many_lines => return None,
            _ if byte == quote => return Some(end + 1),
            _ => end += 1,
        }
    }
    None
}

/// `'a'`, `'\''`; a lifetime is none.
pub(in crate::model::source) fn rust_character(bytes: &[u8], at: usize) -> Option<usize> {
    let length = match *bytes.get(at + 1)? {
        b'\\' => return quoted(bytes, at, false),
        first if first >= 0xF0 => 4,
        first if first >= 0xE0 => 3,
        first if first >= 0xC0 => 2,
        _ => 1,
    };
    let end = at + 1 + length;
    (bytes.get(end) == Some(&b'\'')).then_some(end + 1)
}

/// `#"…"#`, after the `r`.
pub(in crate::model::source) fn rust_raw(bytes: &[u8], at: usize) -> Option<usize> {
    let signs = bytes[at..].iter().take_while(|byte| **byte == b'#').count();
    if bytes.get(at + signs) != Some(&b'"') {
        return None;
    }
    let mut end = at + signs + 1;
    while end < bytes.len() {
        let closed = bytes[end] == b'"'
            && bytes.len() > end + signs
            && bytes[end + 1..=end + signs]
                .iter()
                .all(|byte| *byte == b'#');
        if closed {
            return Some(end + 1 + signs);
        }
        end += 1;
    }
    Some(bytes.len())
}

/// `"x(…)x"`, after the `R`.
pub(in crate::model::source) fn c_raw(bytes: &[u8], at: usize) -> Option<usize> {
    let name = bytes[at + 1..]
        .iter()
        .take(17)
        .position(|byte| *byte == b'(')?;
    let mut closing = vec![b')'];
    closing.extend_from_slice(&bytes[at + 1..at + 1 + name]);
    closing.push(b'"');
    let body = at + name + 2;
    let end = bytes[body..]
        .windows(closing.len())
        .position(|part| part == closing);
    Some(end.map_or(bytes.len(), |end| body + end + closing.len()))
}

pub(in crate::model::source) fn python(bytes: &[u8], at: usize) -> Option<usize> {
    let quote = bytes[at];
    if bytes.get(at + 1) != Some(&quote) || bytes.get(at + 2) != Some(&quote) {
        return quoted(bytes, at, false);
    }
    let mut end = at + 3;
    while end < bytes.len() {
        if bytes[end] == b'\\' {
            end += 2;
        } else if bytes[end..].starts_with(&[quote; 3]) {
            return Some(end + 3);
        } else {
            end += 1;
        }
    }
    Some(bytes.len())
}

/// A template with what is put into it, templates among that.
pub(in crate::model::source) fn template(bytes: &[u8], at: usize) -> usize {
    // How many braces are open in each `${…}` around this place.
    let mut inserts: Vec<usize> = Vec::new();
    let mut in_text = true;
    let mut end = at + 1;
    while let Some(&byte) = bytes.get(end) {
        end += 1;
        match byte {
            b'\\' => end += 1,
            b'`' if in_text && inserts.is_empty() => return end,
            b'`' => in_text = !in_text,
            b'$' if in_text && bytes.get(end) == Some(&b'{') => {
                end += 1;
                inserts.push(0);
                in_text = false;
            }
            _ if in_text => {}
            b'"' | b'\'' => end = quoted(bytes, end - 1, false).unwrap_or(end),
            b'{' => {
                if let Some(open) = inserts.last_mut() {
                    *open += 1;
                }
            }
            b'}' => match inserts.last_mut() {
                Some(open) if *open > 0 => *open -= 1,
                _ => {
                    inserts.pop();
                    in_text = true;
                }
            },
            _ => {}
        }
    }
    bytes.len()
}

/// `/[a/]+/`: a `/` in a class doesn't end it.
pub(in crate::model::source) fn regex(bytes: &[u8], at: usize) -> Option<usize> {
    let mut in_class = false;
    let mut end = at + 1;
    while end < at + MAX_REGEX {
        match *bytes.get(end)? {
            b'\\' => end += 1,
            b'\n' | b'\r' => return None,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'/' if !in_class => return Some(end + 1),
            _ => {}
        }
        end += 1;
    }
    None
}
