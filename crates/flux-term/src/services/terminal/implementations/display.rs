//! A terminal without a program: a screen for text that comes from elsewhere.

use std::sync::Mutex;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::vte::ansi::{Handler, Processor};

use crate::api::{TermSize, TerminalOptions};
use crate::services::terminal::{Terminal, TerminalEvents};

impl Terminal {
    /// A screen that shows the text given to [`feed`](Self::feed), with the colors, the scrollback,
    /// the selection, the search and the links of a terminal. It has no cursor, and what is typed
    /// into it goes nowhere. Of the `options` only the size, the scrollback and the palette matter.
    pub fn display(options: &TerminalOptions) -> (Self, TerminalEvents) {
        let (term, listener, events) = Self::screen(options);
        let display = Self {
            term,
            sender: None,
            shared: listener.0,
            #[cfg(unix)]
            pty: None,
            shell_pid: 0,
            parser: Mutex::default(),
        };
        (display, events)
    }

    /// No program runs here: the screen shows what it is given.
    pub fn is_display(&self) -> bool {
        self.sender.is_none()
    }

    /// Adds `text` to the screen of a display. A line feed starts the next line at its beginning,
    /// as a program's terminal does for it.
    pub fn feed(&self, text: &str) {
        if !self.is_display() || text.is_empty() {
            return;
        }
        let text = text.replace('\n', "\r\n");
        let mut parser = self.parser.lock().unwrap();
        let mut term = self.term.lock();
        parser.advance(&mut *term, text.as_bytes());
        // A program may hold its screen back until it is whole; here nobody would let it go.
        if parser.sync_bytes_count() > 0 {
            parser.stop_sync(&mut *term);
        }
        drop(term);
        self.shared.wake();
    }

    /// The rows the text of a display takes, seen or not: a wrapped line counts by its pieces.
    pub fn text_rows(&self) -> usize {
        let term = self.term.lock();
        let end = term.grid().cursor.point.line.0.max(0) as usize;
        term.history_size() + end + 1
    }

    /// The grid takes the new size. Narrower rows wrap, and the grid makes room for them at its
    /// top, as suits a shell with its prompt at the bottom: text leaves the screen though there are
    /// empty rows under it. A display takes it back.
    pub(super) fn resize_grid(&self, size: TermSize) {
        let mut term = self.term.lock();
        term.resize(size);
        let used = term.grid().cursor.point.line.0 + 1;
        if self.is_display() && term.history_size() > 0 && used < i32::from(size.rows) {
            // The empty rows go, and then come from the history.
            term.resize(TermSize {
                rows: used as u16,
                ..size
            });
            term.resize(size);
        }
    }

    /// Empties a display for the next text.
    pub fn reset(&self) {
        if !self.is_display() {
            return;
        }
        *self.parser.lock().unwrap() = Processor::new();
        self.term.lock().reset_state();
        self.shared.wake();
    }
}
