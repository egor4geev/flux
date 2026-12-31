use alacritty_terminal::vte::{Params, Perform};
use flux_platform::Printed;

use crate::model::transcript::PlainText;

/// What stands where the program wiped its screen: the text before it is no longer in sight there.
const CLEARED: &str = "[the program cleared the screen]";

/// What stands for a full-screen program.
const FULL_SCREEN: &str = "[a full-screen program: what it draws isn't in this output]";

/// A wider gap than this isn't one.
const WIDEST_GAP: usize = 500;

impl PlainText {
    pub(in crate::model::transcript) fn end(&self) -> usize {
        self.gone + self.kept.len()
    }

    pub(in crate::model::transcript) fn read(&mut self) -> Printed {
        self.read = self.end();
        Printed {
            text: self.kept.clone(),
            gone: self.gone,
        }
    }

    pub(in crate::model::transcript) fn begin(&mut self) {
        self.next_line();
        self.full_screen = false;
        self.began = self.end();
    }

    /// Over the limit the oldest lines go, a quarter of it at once.
    pub(in crate::model::transcript) fn make_room(&mut self) {
        if self.kept.len() <= self.limit {
            return;
        }
        let least = self.kept.len() - self.limit + self.limit / 4;
        let least = self.kept.ceil_char_boundary(least);
        // An endless line is cut in its middle.
        let cut = self.kept[least..]
            .find('\n')
            .map_or(least, |line| least + line + 1);
        self.kept.drain(..cut);
        self.gone += cut;
        self.line = self.line.max(self.gone);
    }

    fn put(&mut self, text: char) {
        if self.full_screen {
            return;
        }
        self.write_over();
        self.kept.push(text);
    }

    /// The line the cursor has returned to gives way; what was read of it stays, and a new one
    /// begins.
    fn write_over(&mut self) {
        if !std::mem::take(&mut self.returned) {
            return;
        }
        if self.read > self.line {
            return self.next_line();
        }
        self.kept.truncate(self.line.saturating_sub(self.gone));
    }

    fn end_line(&mut self) {
        self.returned = false;
        if !self.full_screen {
            self.kept.push('\n');
            self.line = self.end();
        }
    }

    /// The cursor is on another line: the text goes on there.
    fn next_line(&mut self) {
        self.returned = false;
        if self.end() > self.line {
            self.end_line();
        }
    }

    /// The screen was wiped. Before the program's first word that is no news: the console of Windows
    /// begins every program so.
    fn note_cleared(&mut self) {
        self.next_line();
        let already = self.kept.trim_end().ends_with(CLEARED);
        if self.end() > self.began && !already {
            self.kept.push_str(CLEARED);
            self.end_line();
        }
    }

    /// The cursor goes to a column of its line, counted from 1.
    fn go_to_column(&mut self, column: usize) {
        if column <= 1 {
            self.returned = true;
            return;
        }
        let from = self.line.saturating_sub(self.gone);
        let width = self.kept.get(from..).unwrap_or_default().chars().count();
        self.gap((column - 1).saturating_sub(width));
    }

    fn gap(&mut self, columns: usize) {
        for _ in 0..columns.min(WIDEST_GAP) {
            self.put(' ');
        }
    }

    fn erase_last(&mut self) {
        if self.end() > self.line.max(self.read) {
            self.kept.pop();
        }
    }

    fn enter_full_screen(&mut self, enters: bool) {
        if enters == self.full_screen {
            return;
        }
        if enters {
            self.next_line();
            self.kept.push_str(FULL_SCREEN);
            self.end_line();
        }
        self.full_screen = enters;
    }
}

impl Perform for PlainText {
    fn print(&mut self, text: char) {
        self.put(text);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => self.end_line(),
            b'\r' => self.returned = true,
            b'\t' => self.put('\t'),
            0x08 => self.erase_last(),
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _: bool, action: char) {
        let first = params.iter().next().and_then(|param| param.first());
        let first = first.copied().map_or(0, usize::from);
        let private = intermediates == b"?";
        match action {
            'h' | 'l' if private => {
                let mut modes = params.iter().flatten();
                if modes.any(|mode| matches!(mode, 47 | 1047 | 1049)) {
                    self.enter_full_screen(action == 'h');
                }
            }
            _ if self.full_screen || !intermediates.is_empty() => {}
            // The console of Windows draws gaps and new lines by moving the cursor.
            'C' => self.gap(first.max(1)),
            'G' => self.go_to_column(first),
            'A' | 'B' | 'E' | 'F' | 'H' | 'd' | 'f' => self.next_line(),
            'J' if first >= 2 => self.note_cleared(),
            'K' if first != 1 => self.write_over(),
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _: bool, byte: u8) {
        if byte == b'c' && intermediates.is_empty() {
            self.full_screen = false;
            self.note_cleared();
        }
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::vte::Parser;

    use super::*;

    fn text(limit: usize) -> PlainText {
        PlainText {
            limit,
            ..PlainText::default()
        }
    }

    fn write(to: &mut PlainText, bytes: &str) {
        Parser::new().advance(to, bytes.as_bytes());
        to.make_room();
    }

    fn plain(bytes: &str) -> String {
        let mut to = text(10_000);
        write(&mut to, bytes);
        to.kept
    }

    #[test]
    fn colors_titles_and_links_are_no_text() {
        assert_eq!(
            plain("\x1b]0;title\x07\x1b[1;31mred\x1b[0m\ttab\r\nнов\u{1f600}\r\n"),
            "red\ttab\nнов\u{1f600}\n"
        );
    }

    #[test]
    fn a_line_written_over_is_one_line_until_it_is_read() {
        let mut to = text(10_000);
        write(&mut to, "one\n10%\r20%\r\x1b[K30%");
        assert_eq!(to.read().text, "one\n30%");
        write(&mut to, "\r40%\r50%\r\n");
        assert_eq!(to.kept, "one\n30%\n50%\n");
        assert_eq!(plain("gone\r\x1b[K\nab\x08c\n"), "\nac\n");
        assert_eq!(plain("same\r\n"), "same\n");
    }

    #[test]
    fn a_wiped_screen_and_a_full_screen_program_are_named() {
        assert_eq!(plain("\x1b[2J\x1b[Hfirst\n"), "first\n");
        assert_eq!(
            plain("first\n\x1b[2J\x1b[3J\x1b[Hsecond\n"),
            format!("first\n{CLEARED}\nsecond\n")
        );
        assert_eq!(
            plain("ls\n\x1b[?1049h\x1b[2Jeditor\n\x1b[?1049lback\n"),
            format!("ls\n{FULL_SCREEN}\nback\n")
        );
    }

    #[test]
    fn the_next_program_wipes_no_words_of_its_own() {
        let mut to = text(10_000);
        write(&mut to, "built");
        to.begin();
        write(&mut to, "\x1b[?25l\x1b[2J\x1b[m\x1b[H\x1b[?25hone\r\n");
        assert_eq!(to.kept, "built\none\n");
        write(&mut to, "\x1b[2J\x1b[Htwo\r\n");
        assert_eq!(to.kept, format!("built\none\n{CLEARED}\ntwo\n"));
    }

    #[test]
    fn a_console_that_moves_the_cursor_reads_as_lines() {
        assert_eq!(
            plain("one\x1b[2;1Htwo\x1b[3Cthree\x1b[4;1H"),
            "one\ntwo   three\n"
        );
        assert_eq!(plain("name\x1b[10Gvalue"), "name     value");
    }

    #[test]
    fn reading_on_loses_and_repeats_nothing_while_lines_go() {
        let mut to = text(400);
        let mut seen = String::new();
        let mut all = String::new();
        for number in 0..200 {
            let line = format!("строка {number}\n");
            all.push_str(&line);
            write(&mut to, &line);
            if number % 7 == 0 {
                let from = seen.len();
                let printed = to.read();
                seen.push_str(&printed.text[from - printed.gone..]);
            }
        }
        assert!(to.kept.len() <= 400 && to.gone > 0);
        assert!(all.starts_with(&seen));
        assert!(all.ends_with(&to.kept) && to.end() == all.len());
        // One endless line.
        let mut to = text(400);
        write(&mut to, &"ю".repeat(1000));
        assert!(to.kept.len() <= 400 && to.end() == 2000);
        write(&mut to, "\rnew");
        assert_eq!(to.kept, "new");
    }
}
