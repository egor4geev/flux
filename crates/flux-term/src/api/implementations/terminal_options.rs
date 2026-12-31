use crate::api::{TermSize, TerminalOptions};
use crate::model::content::Palette;

/// Lines of scrollback by default.
const SCROLLBACK: usize = 10_000;

impl Default for TerminalOptions {
    fn default() -> Self {
        Self {
            command: None,
            cwd: None,
            env: Vec::new(),
            size: TermSize::default(),
            scrollback: SCROLLBACK,
            palette: Palette::default(),
            transcript: None,
        }
    }
}
