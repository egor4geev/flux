//! Safe `{{path.to.field}}` template rendering, JSON dot-path lookups, and char-boundary-safe
//! string truncation for summaries and logs.

use serde_json::Value;

/// Looks up a dot-separated path (e.g. `"trigger.task.key"`, `"items.0.name"`) inside `root`.
pub fn lookup_path<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let mut current = root;
    for segment in path.split('.') {
        match current {
            Value::Object(map) => current = map.get(segment)?,
            Value::Array(items) => {
                let index: usize = segment.parse().ok()?;
                current = items.get(index)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

/// Renders a string containing `{{path}}` placeholders against `context`.
/// Missing paths render as empty strings; unclosed `{{` is left untouched (never panics).
pub fn render_str(template: &str, context: &Value) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("}}") else {
            out.push_str("{{");
            out.push_str(after_open);
            return out;
        };
        let key = after_open[..close].trim();
        if let Some(value) = lookup_path(context, key) {
            out.push_str(&value_to_string(value));
        }
        rest = &after_open[close + 2..];
    }
    out.push_str(rest);
    out
}

/// Recursively renders all string values inside a JSON template against `context`.
/// If a string value is an exact single placeholder `"{{path}}"` resolving to a non-string JSON
/// value (number, bool, array, object), the native JSON value is preserved.
pub fn render_json(template: &Value, context: &Value) -> Value {
    match template {
        Value::String(s) => {
            let trimmed = s.trim();
            if let Some(inner) = trimmed
                .strip_prefix("{{")
                .and_then(|rest| rest.strip_suffix("}}"))
                && !inner.contains("{{")
                && !inner.contains("}}")
                && let Some(resolved) = lookup_path(context, inner.trim())
            {
                return resolved.clone();
            }
            Value::String(render_str(s, context))
        }
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| render_json(v, context)).collect())
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), render_json(v, context)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Formats a JSON value as plain text for string interpolation.
pub fn value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Truncates `text` to at most `max_chars` Unicode scalar values, appending `"…"` if cut.
/// Never panics on multi-byte UTF-8 (Cyrillic, emoji, CJK).
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut chars = text.char_indices();
    if let Some((cut_byte, _)) = chars.nth(max_chars) {
        if max_chars == 1 {
            return "…".to_string();
        }
        // Step back one char so the ellipsis keeps the total <= max_chars.
        let prev_byte = text[..cut_byte]
            .char_indices()
            .next_back()
            .map_or(0, |(idx, _)| idx);
        let mut out = String::with_capacity(prev_byte + '…'.len_utf8());
        out.push_str(&text[..prev_byte]);
        out.push('…');
        out
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn renders_nested_placeholders_and_preserves_native_json_types() {
        let ctx = json!({
            "trigger": {
                "chat_id": -10019284_i64,
                "author": "@sergey",
                "task": { "key": "FLUX-419" }
            },
            "last": { "text": "Готово!" }
        });
        assert_eq!(
            render_str(
                "Task {{trigger.task.key}} by {{trigger.author}}: {{last.text}}",
                &ctx
            ),
            "Task FLUX-419 by @sergey: Готово!"
        );
        assert_eq!(render_str("Missing {{no.such}}!", &ctx), "Missing !");
        assert_eq!(
            render_str("Unclosed {{trigger.author", &ctx),
            "Unclosed {{trigger.author"
        );

        let args = json!({
            "chat_id": "{{trigger.chat_id}}",
            "text": "Re: {{last.text}}"
        });
        let rendered = render_json(&args, &ctx);
        assert_eq!(rendered["chat_id"], json!(-10019284_i64));
        assert_eq!(rendered["text"], json!("Re: Готово!"));
    }

    #[test]
    fn truncates_cyrillic_and_emoji_safely() {
        let cyrillic = "Привет мир 🚀 тест";
        let cut = truncate_chars(cyrillic, 8);
        assert_eq!(cut.chars().count(), 8);
        assert!(cut.ends_with('…'));
        assert_eq!(truncate_chars("коротко", 200), "коротко");
        assert_eq!(truncate_chars("abc", 1), "…");
        assert_eq!(truncate_chars("abc", 0), "");
    }
}
