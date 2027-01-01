use super::super::{Console, ConsoleLine};
use crate::api::*;
use flux_platform::Printed;
use flux_run::clean;
use std::collections::VecDeque;

const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Why an expression failed, without the runtime's own frames under it: a dozen lines from inside Node
/// push the reason itself out of sight.
pub(in crate::model::state) fn reason(text: &str) -> String {
    let inside = |line: &str| {
        line.trim_start().starts_with("at ")
            && (line.contains("<node_internals>") || line.contains("node:internal"))
    };
    let mut lines = text.lines();
    let mut own: Vec<&str> = lines.next().into_iter().collect();
    own.extend(lines.filter(|line| !inside(line)));
    own.join("\n")
}

impl Console {
    /// Lines from oldest to newest.
    pub fn lines(&self) -> &VecDeque<ConsoleLine> {
        &self.lines
    }
    /// Whether an earlier portion was evicted.
    pub fn dropped(&self) -> bool {
        self.dropped
    }
    /// All that is kept as plain text; places in it are counted from the very beginning.
    pub fn printed(&self) -> Printed {
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(&clean(&line.text, false));
            text.push('\n');
        }
        if self.partial {
            text.pop();
        }
        Printed {
            text,
            gone: self.gone,
        }
    }
    /// Removes visible lines while preserving the number sequence.
    pub fn clear(&mut self) {
        *self = Self {
            next: self.next,
            gone: self.gone + self.printed().text.len(),
            ..Self::default()
        }
    }
    pub(in crate::model::state) fn append(&mut self, out: DebugOutput) {
        for part in out.text.split_inclusive('\n') {
            if !self.partial {
                self.next += 1;
                self.lines.push_back(ConsoleLine {
                    number: self.next,
                    kind: out.kind,
                    text: String::new(),
                    place: out.place.clone(),
                    children: out.children,
                });
            }
            self.partial = !part.ends_with('\n');
            if let Some(line) = self.lines.back_mut() {
                let fragment = part.strip_suffix('\n').unwrap_or(part);
                line.text.push_str(fragment);
                self.bytes += fragment.len();
                if !self.partial && line.text.ends_with('\r') {
                    line.text.pop();
                    self.bytes -= 1
                }
            }
            while self.lines.len() > 10000 || (self.bytes > MAX_BYTES && self.lines.len() > 1) {
                if let Some(first) = self.lines.pop_front() {
                    self.gone += clean(&first.text, false).len() + 1;
                    self.bytes -= first.text.len();
                    self.dropped = true
                }
            }
            if self.bytes > MAX_BYTES
                && let Some(last) = self.lines.back_mut()
            {
                // Keep headroom for fragmented lines so single bytes do not copy four MiB each.
                let cut = last
                    .text
                    .ceil_char_boundary((self.bytes - MAX_BYTES).max(64 * 1024));
                let before = clean(&last.text, false).len();
                last.text.drain(..cut);
                self.gone += before.saturating_sub(clean(&last.text, false).len());
                self.bytes -= cut;
                self.dropped = true
            }
        }
    }
    pub(in crate::model::state) fn result(&mut self, text: &str, failed: bool) {
        self.partial = false;
        self.append(DebugOutput {
            kind: if failed {
                OutputKind::Stderr
            } else {
                OutputKind::Console
            },
            text: format!("{text}\n"),
            place: None,
            children: None,
        })
    }
}
