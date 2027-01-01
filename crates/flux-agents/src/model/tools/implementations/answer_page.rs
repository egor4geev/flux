use std::fmt::Write as _;

use crate::model::tools::{AnswerPage, MAX_ANSWER_BYTES};

/// For the lines this adds to the head: two places and what is said of them.
const ROOM_FOR_PLACES: usize = 256;

impl AnswerPage<'_> {
    /// The answer: the head, the places, an empty line and the part of the text. Never longer than
    /// [`MAX_ANSWER_BYTES`]; cut at the end of a line, a line too long for that — between two
    /// characters.
    pub fn write(&self) -> String {
        let head = self.head.trim_end();
        let mut answer = head[..head.floor_char_boundary(MAX_ANSWER_BYTES / 2)].to_string();
        let room = MAX_ANSWER_BYTES - answer.len() - ROOM_FOR_PLACES;
        let start = self.start(room);
        let end = self.end(start, room);
        let whole = self.gone + self.text.len();
        if self.offset.is_some_and(|asked| asked < self.gone)
            || self.offset.is_none() && self.gone > 0 && start == 0
        {
            let _ = write!(
                answer,
                "\nnote: what was before byte {} is no longer in memory",
                self.gone
            );
        } else if self.offset.is_some_and(|asked| asked > whole) {
            let _ = write!(answer, "\nnote: there are only {whole} bytes so far");
        }
        let _ = write!(answer, "\noffset: {}", self.gone + start);
        if end < self.text.len() || self.goes_on {
            let _ = write!(answer, "\nnext_offset: {}", self.gone + end);
        }
        answer.push_str("\n\n");
        answer.push_str(&self.text[start..end]);
        answer
    }

    /// The end of the text begins at the beginning of a line, when there is one.
    fn start(&self, room: usize) -> usize {
        let text = self.text;
        if let Some(asked) = self.offset {
            let asked = asked.saturating_sub(self.gone).min(text.len());
            return text.ceil_char_boundary(asked);
        }
        let start = text.ceil_char_boundary(text.len().saturating_sub(room));
        let next_line = text[start..].find('\n').map(|at| start + at + 1);
        next_line
            .filter(|line| start > 0 && *line < text.len())
            .unwrap_or(start)
    }

    fn end(&self, start: usize, room: usize) -> usize {
        let end = self
            .text
            .floor_char_boundary((start + room).min(self.text.len()));
        if end == self.text.len() {
            return end;
        }
        let last_line = self.text[start..end].rfind('\n');
        last_line.map_or(end, |at| start + at + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(answer: &str) -> Option<usize> {
        let line = |line: &str| line.strip_prefix("next_offset: ")?.parse().ok();
        answer.lines().find_map(line)
    }

    fn read_on(text: &str, gone: usize) -> String {
        let mut page = AnswerPage {
            head: "state: running",
            text,
            gone,
            offset: Some(gone),
            goes_on: false,
        };
        let mut read = String::new();
        loop {
            let answer = page.write();
            assert!(answer.len() <= MAX_ANSWER_BYTES, "{}", answer.len());
            read.push_str(answer.split_once("\n\n").unwrap().1);
            let Some(next) = next(&answer) else {
                return read;
            };
            assert_eq!(next, gone + read.len());
            page.offset = Some(next);
        }
    }

    #[test]
    fn nothing_is_lost_or_repeated_through_long_and_short_lines() {
        let text = "я😀\n".repeat(9000) + &"😀".repeat(20000);
        assert_eq!(read_on(&text, 0), text);
        assert_eq!(read_on(&text, 27), text);
        assert_eq!(read_on("", 0), "");
    }

    #[test]
    fn the_end_is_whole_lines() {
        let text = "строка\n".repeat(5000);
        let page = AnswerPage {
            head: "run_id: 1",
            text: &text,
            ..AnswerPage::default()
        };
        let answer = page.write();
        assert!(answer.len() <= MAX_ANSWER_BYTES);
        assert!(answer.ends_with("\n\nстрока\n") || answer.ends_with("строка\nстрока\n"));
        assert!(answer.split_once("\n\n").unwrap().1.starts_with("строка\n"));
        assert_eq!(next(&answer), None);
        let answer = AnswerPage {
            goes_on: true,
            ..page
        }
        .write();
        assert_eq!(next(&answer), Some(text.len()));
    }

    #[test]
    fn what_is_gone_is_told() {
        let page = |offset| AnswerPage {
            head: "run_id: 1",
            text: "two\n",
            gone: 4,
            offset,
            goes_on: false,
        };
        for offset in [None, Some(0)] {
            let answer = page(offset).write();
            assert!(
                answer.contains("before byte 4 is no longer in memory"),
                "{answer}"
            );
            assert!(answer.ends_with("offset: 4\n\ntwo\n"), "{answer}");
        }
        assert!(!page(Some(4)).write().contains("note"));
        let past = page(Some(100)).write();
        assert!(past.contains("only 8 bytes so far") && past.ends_with("offset: 8\n\n"));
    }

    #[test]
    fn a_long_head_leaves_room_for_the_text() {
        let page = AnswerPage {
            head: &"ы".repeat(MAX_ANSWER_BYTES),
            text: "the text",
            ..AnswerPage::default()
        };
        let answer = page.write();
        assert!(answer.len() <= MAX_ANSWER_BYTES && answer.ends_with("\n\nthe text"));
    }
}
