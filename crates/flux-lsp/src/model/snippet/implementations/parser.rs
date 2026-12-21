use crate::model::snippet::Parser;

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn push(&mut self, c: char) {
        self.text.push(c);
        self.len += 1;
    }

    /// Text and constructs up to the end, or, inside a placeholder, up to its unescaped `}` (not
    /// consumed).
    pub(in crate::model::snippet) fn sequence(&mut self, nested: bool) {
        while let Some(c) = self.peek() {
            match c {
                '\\' => match self.chars.get(self.pos + 1) {
                    Some(&escaped @ ('$' | '}' | '\\')) => {
                        self.push(escaped);
                        self.pos += 2;
                    }
                    _ => {
                        self.push('\\');
                        self.pos += 1;
                    }
                },
                '}' if nested => return,
                '$' => {
                    let saved = (self.pos, self.text.len(), self.len, self.stops.len());
                    if !self.construct() {
                        // Not a construct: a literal '$'.
                        self.pos = saved.0;
                        self.text.truncate(saved.1);
                        self.len = saved.2;
                        self.stops.truncate(saved.3);
                        self.push('$');
                        self.pos += 1;
                    }
                }
                c => {
                    self.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    /// A construct starting at `$`; `false` if there is none.
    fn construct(&mut self) -> bool {
        self.pos += 1;
        if let Some(number) = self.number() {
            self.stops.push((number, self.len..self.len));
            return true;
        }
        if self.name().is_some() {
            // A variable without a value.
            return true;
        }
        if self.peek() != Some('{') {
            return false;
        }
        self.pos += 1;
        if let Some(number) = self.number() {
            let start = self.len;
            match self.peek() {
                Some('}') => {}
                Some(':') => {
                    self.pos += 1;
                    self.sequence(true);
                    if self.peek() != Some('}') {
                        return false;
                    }
                }
                Some('|') => {
                    self.pos += 1;
                    if !self.choice() {
                        return false;
                    }
                }
                Some('/') => {
                    if !self.transform() {
                        return false;
                    }
                }
                _ => return false,
            }
            self.pos += 1;
            self.stops.push((number, start..self.len));
            return true;
        }
        if self.name().is_some() {
            match self.peek() {
                Some('}') => {}
                // The default text stays.
                Some(':') => {
                    self.pos += 1;
                    self.sequence(true);
                    if self.peek() != Some('}') {
                        return false;
                    }
                }
                Some('/') => {
                    if !self.transform() {
                        return false;
                    }
                }
                _ => return false,
            }
            self.pos += 1;
            return true;
        }
        false
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let digits: String = self.chars[start..self.pos].iter().collect();
        digits.parse().ok().or_else(|| {
            self.pos = start;
            None
        })
    }

    fn name(&mut self) -> Option<()> {
        if !self
            .peek()
            .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        {
            return None;
        }
        while self
            .peek()
            .is_some_and(|c| c == '_' || c.is_ascii_alphanumeric())
        {
            self.pos += 1;
        }
        Some(())
    }

    /// `one,two|}` after `${1|`: inserts the first option; stops before the `}`.
    fn choice(&mut self) -> bool {
        let mut first = true;
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    let escaped = match self.chars.get(self.pos + 1) {
                        Some(&e @ ('$' | '}' | '\\' | ',' | '|')) => {
                            self.pos += 2;
                            e
                        }
                        _ => {
                            self.pos += 1;
                            '\\'
                        }
                    };
                    if first {
                        self.push(escaped);
                    }
                }
                ',' => {
                    first = false;
                    self.pos += 1;
                }
                '|' => {
                    self.pos += 1;
                    return self.peek() == Some('}');
                }
                c => {
                    if first {
                        self.push(c);
                    }
                    self.pos += 1;
                }
            }
        }
        false
    }

    /// `/regex/format/flags` up to (not including) the closing `}`: skipped. The format may hold
    /// its own `${1:/upcase}`.
    fn transform(&mut self) -> bool {
        let mut slashes = 0;
        let mut depth = 0;
        while let Some(c) = self.peek() {
            match c {
                '\\' => self.pos += 2,
                '$' if self.chars.get(self.pos + 1) == Some(&'{') => {
                    depth += 1;
                    self.pos += 2;
                }
                '}' if depth > 0 => {
                    depth -= 1;
                    self.pos += 1;
                }
                '/' if depth == 0 => {
                    slashes += 1;
                    self.pos += 1;
                }
                '}' if slashes == 3 => return true,
                _ => self.pos += 1,
            }
        }
        false
    }
}
