//! A terminal shown by another view (the run panel): what its owner does with the program, and a
//! terminal without one, for a text the owner has.

use std::path::PathBuf;

use flux_term::{Terminal, TerminalOptions};
use gpui::{App, Context, Entity, Window};

use crate::actions::Clear;
use crate::api::SpawnSpec;
use crate::model::palette::palette;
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
