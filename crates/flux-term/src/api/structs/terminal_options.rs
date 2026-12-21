use std::path::PathBuf;

use crate::api::TermSize;
use crate::model::content::Palette;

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
