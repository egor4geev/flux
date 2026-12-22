use crate::services::shell::{Decoder, Escape};

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) -> String {
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(bytes);
        let mut text = String::with_capacity(data.len());
        let mut rest = &data[..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(valid) => {
                    text.push_str(valid);
                    break;
                }
                Err(error) => {
                    let (valid, after) = rest.split_at(error.valid_up_to());
                    text.push_str(std::str::from_utf8(valid).unwrap_or_default());
                    match error.error_len() {
                        Some(len) => {
                            text.push('\u{fffd}');
                            rest = &after[len..];
                        }
                        None => {
                            self.partial = after.to_vec();
                            break;
                        }
                    }
                }
            }
        }
        self.clean(&text)
    }

    pub fn finish(&mut self) -> String {
        let mut text = String::new();
        if !self.partial.is_empty() {
            text.push('\u{fffd}');
            self.partial.clear();
        }
        if std::mem::take(&mut self.carriage) {
            text.push('\r');
        }
        text
    }

    fn clean(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match self.escape {
                Escape::None => {}
                Escape::Start => {
                    self.escape = match c {
                        '[' => Escape::Csi,
                        ']' => Escape::Osc,
                        '(' | ')' | '*' | '+' | '#' | '%' => Escape::Single,
                        _ => Escape::None,
                    };
                    continue;
                }
                Escape::Csi => {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        self.escape = Escape::None;
                    }
                    continue;
                }
                Escape::Osc => {
                    match c {
                        '\u{7}' => self.escape = Escape::None,
                        '\u{1b}' => self.escape = Escape::OscEsc,
                        _ => {}
                    }
                    continue;
                }
                Escape::OscEsc => {
                    self.escape = if c == '\\' { Escape::None } else { Escape::Osc };
                    continue;
                }
                Escape::Single => {
                    self.escape = Escape::None;
                    continue;
                }
            }
            if std::mem::take(&mut self.carriage) {
                if c == '\n' {
                    out.push('\n');
                    continue;
                }
                out.push('\r');
            }
            match c {
                '\u{1b}' => self.escape = Escape::Start,
                '\r' => self.carriage = true,
                '\n' | '\t' => out.push(c),
                c if c.is_control() => {}
                c => out.push(c),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::shell::append;

    #[test]
    fn decoder_strips_ansi_and_handles_cr() {
        let mut dec = Decoder::default();
        let text = dec.feed(b"\x1b[32mok\x1b[0m\r\nstep 1\rstep 2");
        let mut shown = String::new();
        append(&mut shown, &text);
        assert_eq!(shown, "ok\nstep 2");
    }
}
