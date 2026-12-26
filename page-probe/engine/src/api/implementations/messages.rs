use crate::{Command, Event};

const MAX_MESSAGE_BYTES: usize = 256 * 1024;
impl Command<'_> {
    pub fn encode(&self) -> Result<String, &'static str> {
        let text = serde_json::to_string(self).map_err(|_| "Invalid page command")?;
        if text.len() > MAX_MESSAGE_BYTES {
            return Err("Page command too large");
        }
        Ok(text)
    }
}
impl Event {
    pub fn decode(text: &str) -> Result<Self, &'static str> {
        if text.len() > MAX_MESSAGE_BYTES {
            return Err("Page event too large");
        }
        let event = serde_json::from_str(text).map_err(|_| "Invalid page event")?;
        match &event {
            Self::Size { width, height }
                if !(1..=16384).contains(width) || !(1..=16384).contains(height) =>
            {
                Err("Invalid page size")
            }
            Self::Note { x, y, text }
                if !x.is_finite() || !y.is_finite() || text.trim().is_empty() =>
            {
                Err("Invalid note")
            }
            _ => Ok(event),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use serde_json::json;
    #[test]
    fn only_known_events_with_bounded_payloads() {
        assert_eq!(Event::decode(r#"{"flux":"ready"}"#), Ok(Event::Ready));
        for bad in [
            r#"{"flux":"open","url":"file:///"}"#,
            r#"{"flux":"size","width":0,"height":3}"#,
            r#"{"flux":"answer","id":"a","choice":1,"trusted":true}"#,
        ] {
            assert!(Event::decode(bad).is_err());
        }
        assert!(Event::decode(&" ".repeat(MAX_MESSAGE_BYTES + 1)).is_err());
    }
    #[test]
    fn failed_update_preserves_the_document() {
        let mut doc = Document::new("<div/>".into(), json!([1])).unwrap();
        assert!(doc.update(json!("x".repeat(MAX_MESSAGE_BYTES))).is_err());
        assert_eq!(doc.data(), &json!([1]));
        doc.update(json!([2])).unwrap();
        assert_eq!(doc.html(), "<div/>");
        assert_eq!(doc.data(), &json!([2]));
    }
}
