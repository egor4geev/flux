//! An unfinished tool input read as far as it goes: open strings and containers closed.

use serde_json::Value;

/// Parses an unfinished tool-input JSON string by closing open strings/containers.
pub fn parse_partial_json(text: &str) -> Option<Value> {
    let mut candidate = text.trim_end().to_string();
    for _ in 0..4 {
        if candidate.is_empty() {
            return None;
        }
        if let Some(value) = close_and_parse(&candidate) {
            return Some(value);
        }
        let cut = last_separator(&candidate)?;
        candidate.truncate(cut);
    }
    None
}

fn close_and_parse(text: &str) -> Option<Value> {
    let mut closers = Vec::new();
    let (mut in_string, mut escaped) = (false, false);
    for c in text.chars() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => closers.push('}'),
            '[' => closers.push(']'),
            '}' | ']' => {
                closers.pop();
            }
            _ => {}
        }
    }
    let mut closed = text.to_string();
    if in_string {
        if escaped {
            closed.pop();
        }
        closed.push('"');
    } else if closed.ends_with(':') {
        closed.push_str("null");
    } else if closed.ends_with(',') {
        closed.pop();
    }
    closed.extend(closers.iter().rev());
    serde_json::from_str(&closed).ok()
}

fn last_separator(text: &str) -> Option<usize> {
    let (mut in_string, mut escaped) = (false, false);
    let mut last = None;
    for (index, c) in text.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            ',' => last = Some(index),
            _ => {}
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unfinished_tool_input_shows_what_is_known() {
        assert_eq!(
            parse_partial_json(r#"{"command": "cargo te"#),
            Some(json!({ "command": "cargo te" }))
        );
        assert_eq!(
            parse_partial_json(r#"{"command": "cargo test", "descri"#),
            Some(json!({ "command": "cargo test" }))
        );
        assert_eq!(
            parse_partial_json(r#"{"command": "x", "description":"#),
            Some(json!({ "command": "x", "description": null }))
        );
        assert_eq!(
            parse_partial_json(r#"{"file_path": "/a/b.rs", "edits": [{"old_string": "a\"b"#),
            Some(json!({ "file_path": "/a/b.rs", "edits": [{ "old_string": "a\"b" }] }))
        );
        assert_eq!(parse_partial_json("{"), Some(json!({})));
        assert_eq!(parse_partial_json(""), None);
    }
}
