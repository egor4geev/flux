//! A terminal shown by another view (the run panel): what its owner does with the program, and a
//! terminal without one, for a text the owner has.

use std::path::PathBuf;

use flux_term::{ScrollDelta, TermSize, Terminal, TerminalOptions};
use gpui::{App, Context, Entity, Pixels, Size, Window, px, size};

use super::terminal_view::{PADDING_X, PADDING_Y};
use crate::actions::Clear;
use crate::api::SpawnSpec;
use crate::model::palette::palette;
use crate::ui::element::Metrics;
use crate::ui::view::TerminalView;
use flux_base::theme::Theme;

impl TerminalView {
    /// A screen without a program: it shows the text given to [`feed`](Self::feed) with everything
    /// a terminal has for reading — colors, links, selection, search, scrollback — and leaves the
    /// keys to its owner. `root` is the project, where relative paths in the text are looked up.
    pub fn display(root: Option<PathBuf>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let (terminal, events) = Terminal::display(&TerminalOptions {
            palette: palette(Theme::get(cx)),
            ..TerminalOptions::default()
        });
        let spec = SpawnSpec {
            cwd: root.clone(),
            hosted: true,
            ..SpawnSpec::default()
        };
        Self::show(terminal, events, spec, root, window, cx)
    }

    /// Adds `text` to what a [`display`](Self::display) shows.
    pub fn feed(&self, text: &str) {
        self.terminal.feed(text);
    }

    /// Empties a [`display`](Self::display) for the next text.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.stop_scroll_glide();
        self.links = Default::default();
        self.terminal.reset();
        cx.notify();
    }

    /// The columns a terminal has in a place `width` wide.
    pub fn columns_in(width: f32, window: &Window) -> usize {
        let inner = size(px(width - 2. * PADDING_X), px(0.));
        Metrics::new(window).grid(inner).columns.into()
    }

    /// Shows the beginning of `text` in a [`display`](Self::display) with so many `columns`, where
    /// longer lines wrap, and with as many rows as the text takes, up to `most`: the rest is
    /// scrolled to. Returns the rows; its place has to be [`place_for`](Self::place_for) them.
    pub fn show_text(
        &mut self,
        text: &str,
        columns: usize,
        most: usize,
        cx: &mut Context<Self>,
    ) -> usize {
        self.reset(cx);
        let grid = |rows: usize| TermSize {
            columns: columns.min(u16::MAX as usize) as u16,
            rows: rows.min(u16::MAX as usize) as u16,
            ..TermSize::default()
        };
        self.terminal.resize(grid(most));
        self.terminal.feed(text);
        let rows = self.terminal.text_rows().min(most);
        self.terminal.resize(grid(rows));
        self.terminal.scroll(ScrollDelta::Top);
        rows
    }

    /// The size of the place where a terminal has so many `columns` and `rows`.
    pub fn place_for(columns: usize, rows: usize, window: &Window) -> Size<Pixels> {
        let metrics = Metrics::new(window);
        // With something to spare: the layout rounds, and a column less would wrap the text anew.
        size(
            metrics.cell_width * (columns as f32 + 0.5) + px(2. * PADDING_X),
            metrics.line_height * rows as f32 + px(2. * PADDING_Y + 2.),
        )
    }

    /// ⌘K: what a shown text is, its owner decides.
    pub(in crate::ui::view) fn clear_screen(
        &mut self,
        _: &Clear,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.terminal.is_display() {
            true => cx.propagate(),
            false => self.clear(cx),
        }
    }

    /// Another view shows this terminal ([`SpawnSpec::hosted`]).
    pub(crate) fn is_hosted(&self) -> bool {
        self.spec.hosted
    }

    /// Where its keys are looked up. A hosted one has no shell to leave the keys to; its program
    /// may read them itself all the same (a REPL, a full-screen program): `reads_keys`.
    pub(crate) fn key_context(&self) -> &'static str {
        match self.is_hosted() {
            true if self.terminal.reads_keys() => "Terminal hosted reads_keys",
            true => "Terminal hosted",
            false => "Terminal",
        }
    }

    /// How the program ended: its code, none for a signal. `None` while it runs.
    pub fn ended(&self) -> Option<Option<i32>> {
        self.exited
    }

    /// Asks the program to end, as ^C does; its last words stay on the screen
    /// ([`TerminalViewEvent::ProcessEnded`] follows).
    ///
    /// [`TerminalViewEvent::ProcessEnded`]: crate::api::TerminalViewEvent::ProcessEnded
    pub fn stop(&self) {
        self.terminal.stop();
    }

    /// Ends the program and what it started at once.
    pub fn kill(&self) {
        self.terminal.kill();
    }

    /// What does [`kill`](Self::kill) without the view in hand: when Flux quits, there is no way
    /// back to it.
    pub fn killer(&self) -> impl FnOnce() + Send + 'static + use<> {
        self.terminal.killer()
    }
}
