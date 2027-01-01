use flux_platform::Printed;

use crate::model::parsing::clean;
use crate::model::test_run::OutputLog;

impl OutputLog {
    /// Adds `text`; over `limit` bytes the oldest lines go, a quarter at once.
    pub(in crate::model::test_run) fn push(&mut self, text: &str, limit: usize) {
        self.text.push_str(text);
        if self.text.len() <= limit {
            return;
        }
        let excess = self.text.len() - limit + limit / 4;
        let cut = self.text.as_bytes()[excess..]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(self.text.len(), |line| excess + line + 1);
        let plain = clean(&self.text[..cut], false);
        // The retained log starts on a complete line, possibly inside a PEM block.
        if self.inside_key || self.text[..cut].contains("PRIVATE KEY-----") {
            for line in plain.lines() {
                if line.contains("PRIVATE KEY-----") {
                    if line.contains("-----BEGIN ") {
                        self.inside_key = true
                    }
                    if line.contains("-----END ") {
                        self.inside_key = false
                    }
                }
            }
        }
        self.plain_dropped += plain.len();
        self.text.drain(..cut);
        self.dropped += cut;
    }

    /// What is kept without its styles; places in it are counted from the very beginning.
    pub fn printed(&self) -> Printed {
        Printed {
            text: clean(&self.text, false),
            gone: self.plain_dropped,
        }
    }

    /// What is kept: whole lines, unless the text is one endless line.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The beginning is gone.
    pub fn is_cut(&self) -> bool {
        self.dropped > 0
    }

    /// The end of the text, counted from its very beginning: for [`since`](Self::since) later.
    pub fn end(&self) -> usize {
        self.dropped + self.text.len()
    }

    /// What came after `end`; none when a part of it is gone already.
    pub fn since(&self, end: usize) -> Option<&str> {
        self.text.get(end.checked_sub(self.dropped)?..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_lines_go_and_the_reader_notices() {
        let mut log = OutputLog::default();
        log.push("one\n", 100);
        let end = log.end();
        log.push("два\n", 100);
        assert_eq!(log.since(end), Some("два\n"));
        assert_eq!(log.since(log.end()), Some(""));
        assert!(!log.is_cut());

        for line in 0..40 {
            log.push(&format!("line {line}\n"), 100);
        }
        assert!(log.text().len() <= 100, "{}", log.text().len());
        assert!(log.is_cut());
        assert!(log.text().starts_with("line "));
        assert!(log.text().ends_with("line 39\n"));
        assert_eq!(log.since(end), None);
        let end = log.end();
        log.push("last\n", 100);
        assert_eq!(log.since(end), Some("last\n"));

        // Without the styles as well, a place counted from the beginning stays good.
        let mut log = OutputLog::default();
        let mut whole = String::new();
        for line in 0..40 {
            log.push(&format!("\x1b[31mline {line}\x1b[0m\n"), 100);
            whole.push_str(&format!("line {line}\n"));
            let printed = log.printed();
            assert_eq!(whole[printed.gone..], printed.text);
        }

        // One endless line: nothing of it can be shown as a line.
        let mut log = OutputLog::default();
        log.push(&"ю".repeat(200), 100);
        assert!(log.text().len() <= 100);
    }
}
