//! The crate's vocabulary: the size and options a terminal starts with, the events it reports,
//! and what the UI hands it for scrolling and selection.

use std::path::PathBuf;

use crate::model::content::Palette;

/// Lines of scrollback by default.
const SCROLLBACK: usize = 10_000;

/// The size of the terminal: the grid in cells and one cell in pixels (programs may ask for the
/// latter, and the kernel passes it on with the window size).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSize {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl Default for TermSize {
    fn default() -> Self {
        Self {
            columns: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        }
    }
}

/// How to start a terminal.
#[derive(Debug, Clone)]
pub struct TerminalOptions {
    /// The program and its arguments; `None` — the user's login shell.
    pub command: Option<(String, Vec<String>)>,
    /// The starting directory; `None` — Flux's own.
    pub cwd: Option<PathBuf>,
    /// Extra environment variables (on top of Flux's environment and the terminal's own).
    pub env: Vec<(String, String)>,
    pub size: TermSize,
    /// Lines of scrollback.
    pub scrollback: usize,
    pub palette: Palette,
}

impl Default for TerminalOptions {
    fn default() -> Self {
        Self {
            command: None,
            cwd: None,
            env: Vec::new(),
            size: TermSize::default(),
            scrollback: SCROLLBACK,
            palette: Palette::default(),
        }
    }
}

/// What happened in the terminal, for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalEvent {
    /// The screen changed: redraw. Coalesced: at most one is waiting until it is received.
    Wakeup,
    /// The program set the title (OSC 0, 2); `None` — reset it.
    Title(Option<String>),
    Bell,
    /// The program put text on the clipboard (OSC 52).
    Clipboard(String),
    /// The program exited; its code, if it exited normally. Nothing follows.
    Exit(Option<i32>),
}

/// Scrolling the view through the scrollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDelta {
    /// Lines; positive is up, into the history.
    Lines(i32),
    PageUp,
    PageDown,
    Top,
    /// Back to the live screen.
    Bottom,
}

/// What a mouse selection takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionKind {
    /// Cell by cell (a drag).
    Simple,
    /// Whole words (a double click).
    Word,
    /// Whole lines (a triple click).
    Line,
    /// A rectangle (⌥-drag).
    Block,
}

/// Which half of a cell the mouse is over: selecting from the right half of a cell starts after
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A process running in the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    /// "zsh", "cargo", "vim".
    pub name: String,
}
