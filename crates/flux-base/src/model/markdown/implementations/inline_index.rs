//! Single-pass precomputed index for inline Markdown delimiters.

use std::collections::HashMap;
use std::ops::Range;

use crate::model::markdown::{InlineIndex, TextColor};

use super::inline_parsing::run_length;

impl InlineIndex {
    /// Builds the delimiter index for `chars` in two linear passes (backtick runs, then brackets,
    /// parens, marker/strikethrough closers, and blank lines).
    pub(in crate::model::markdown) fn new(chars: &[char]) -> Self {
        let backticks = index_backticks(chars);
        let mut brackets = HashMap::new();
        let mut bracket_stack = Vec::new();
        let mut parens = HashMap::new();
        let mut paren_stack = Vec::new();
        let mut marker_closers = Vec::new();
        let mut strike_closers = Vec::new();
        let mut blank_lines = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '\\' if chars.get(i + 1).is_some_and(char::is_ascii_punctuation) => i += 2,
                '`' => {
                    let run = run_length(chars, i, '`');
                    i = find_backticks_in(&backticks, i + run, run, chars.len())
                        .map_or(i + run, |end| end + run);
                }
                '[' => {
                    bracket_stack.push(i);
                    i += 1;
                }
                ']' => {
                    if let Some(open) = bracket_stack.pop() {
                        brackets.insert(open, i);
                    }
                    i += 1;
                }
                '(' => {
                    paren_stack.push(i);
                    i += 1;
                }
                ')' => {
                    if let Some(open) = paren_stack.pop() {
                        parens.insert(open, i);
                    }
                    i += 1;
                }
                '=' => {
                    let run = run_length(chars, i, '=');
                    if run == 2 && can_close_marker(chars, i) {
                        marker_closers.push(i);
                    }
                    i += run;
                }
                '~' => {
                    let run = run_length(chars, i, '~');
                    if run == 2 && i > 0 && !chars[i - 1].is_whitespace() {
                        strike_closers.push(i);
                    }
                    i += run;
                }
                '\n' if i > 0 && chars[i - 1] == '\n' => {
                    blank_lines.push(i);
                    bracket_stack.clear();
                    paren_stack.clear();
                    i += 1;
                }
                _ => i += 1,
            }
        }
        Self {
            backticks,
            brackets,
            parens,
            marker_closers,
            strike_closers,
            blank_lines,
        }
    }

    /// Start of the first exact-length backtick run at or after `from` fitting within `limit`.
    pub(in crate::model::markdown) fn find_backticks(
        &self,
        from: usize,
        len: usize,
        limit: usize,
    ) -> Option<usize> {
        find_backticks_in(&self.backticks, from, len, limit)
    }

    /// Closing `==` for a marker highlight opened at `start`, staying within `limit` and refusing
    /// ordinary comparisons (`a == b`, `a==b`, `===`, `!==`, `==>`, `<==`).
    pub(in crate::model::markdown) fn marker_end(
        &self,
        chars: &[char],
        start: usize,
        limit: usize,
    ) -> Option<usize> {
        if !can_open_marker(chars, start, limit) {
            return None;
        }
        let from = start + 2;
        let idx = self.marker_closers.partition_point(|&pos| pos <= from);
        let end = *self.marker_closers.get(idx)?;
        (end + 2 <= limit && !self.has_blank_line(from, end)).then_some(end)
    }

    /// Closing `~~` for strikethrough opened at `start`, staying within `limit`.
    pub(in crate::model::markdown) fn strike_end(
        &self,
        chars: &[char],
        start: usize,
        limit: usize,
    ) -> Option<usize> {
        let from = start + 2;
        if from >= limit || chars[from].is_whitespace() || chars[from] == '~' {
            return None;
        }
        let idx = self.strike_closers.partition_point(|&pos| pos <= from);
        let end = *self.strike_closers.get(idx)?;
        (end + 2 <= limit && !self.has_blank_line(from, end)).then_some(end)
    }

    /// Matches `:color[text]` at `start` in O(1) using precomputed brackets, staying within `limit`.
    pub(in crate::model::markdown) fn color_span_at(
        &self,
        chars: &[char],
        start: usize,
        limit: usize,
    ) -> Option<(TextColor, Range<usize>, usize)> {
        if start >= limit || chars[start] != ':' {
            return None;
        }
        if start > 0 && (chars[start - 1] == ':' || chars[start - 1].is_alphanumeric()) {
            return None;
        }
        let mut name_end = start + 1;
        while name_end < limit && chars[name_end].is_ascii_lowercase() && name_end - start <= 8 {
            name_end += 1;
        }
        if name_end >= limit || chars[name_end] != '[' {
            return None;
        }
        let name: String = chars[start + 1..name_end].iter().collect();
        let role = TextColor::parse(&name)?;
        let close = *self.brackets.get(&name_end)?;
        (close < limit && close > name_end + 1).then_some((role, name_end + 1..close, close + 1))
    }

    /// Matches `[text](target)`, `[text][ref]`, or `` [`code`] `` at `start` in O(1), within `limit`.
    pub(in crate::model::markdown) fn link_at(
        &self,
        chars: &[char],
        start: usize,
        limit: usize,
    ) -> Option<(Range<usize>, usize)> {
        let close = *self.brackets.get(&start)?;
        if close >= limit {
            return None;
        }
        let label = start + 1..close;
        match (close + 1 < limit).then(|| chars[close + 1]) {
            Some('(') => {
                let end = *self.parens.get(&(close + 1))?;
                (end < limit).then_some((label, end + 1))
            }
            Some('[') => {
                let end = *self.brackets.get(&(close + 1))?;
                (end < limit).then_some((label, end + 1))
            }
            _ => {
                let inner = &chars[label.clone()];
                let code = inner.first() == Some(&'`') && inner.last() == Some(&'`');
                code.then_some((label, close + 1))
            }
        }
    }

    fn has_blank_line(&self, from: usize, to: usize) -> bool {
        let idx = self.blank_lines.partition_point(|&pos| pos <= from);
        self.blank_lines.get(idx).is_some_and(|&pos| pos < to)
    }
}

fn index_backticks(chars: &[char]) -> HashMap<usize, Vec<usize>> {
    let mut backticks: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            let run = run_length(chars, i, '`');
            backticks.entry(run).or_default().push(i);
            i += run;
        } else {
            i += 1;
        }
    }
    backticks
}

fn find_backticks_in(
    backticks: &HashMap<usize, Vec<usize>>,
    from: usize,
    len: usize,
    limit: usize,
) -> Option<usize> {
    let positions = backticks.get(&len)?;
    let idx = positions.partition_point(|&pos| pos < from);
    let pos = *positions.get(idx)?;
    (pos + len <= limit).then_some(pos)
}

fn can_open_marker(chars: &[char], start: usize, limit: usize) -> bool {
    let from = start + 2;
    if from >= limit {
        return false;
    }
    if start > 0 && is_marker_blocker_before(chars[start - 1]) {
        return false;
    }
    let first = chars[from];
    !first.is_whitespace() && first != '=' && first != '>'
}

fn can_close_marker(chars: &[char], end: usize) -> bool {
    if end == 0 {
        return false;
    }
    let prev = chars[end - 1];
    if prev.is_whitespace() || matches!(prev, '!' | '<' | '>') {
        return false;
    }
    !chars
        .get(end + 2)
        .is_some_and(|&next| next.is_alphanumeric() || next == '=' || next == '>')
}

fn is_marker_blocker_before(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '=' | '!' | '<' | '>')
}
