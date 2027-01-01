use std::borrow::Cow;
use std::io;
#[cfg(unix)]
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use alacritty_terminal::event_loop::{EventLoop, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side as GridSide};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode as AlacrittyMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{ClearMode, CursorShape as AnsiCursorShape, Handler};
use futures::channel::mpsc;

use crate::api::{ProcessInfo, ScrollDelta, SelectionKind, Side, TermSize, TerminalOptions};
use crate::model::content::{
    CellFlags, Content, Cursor, CursorShape, GridPoint, Palette, RenderCell, SelectionBounds,
    TermMode,
};
use crate::model::links::{self, Link};
use crate::model::search::{self, SearchError, SearchOptions, SearchResults};
use crate::services::terminal::{
    Listener, Shared, TappedPty, Terminal, TerminalEvents, cell_colors, clamp, grid_point,
};
use crate::services::{process, shell};

impl Terminal {
    /// Starts the program on a new PTY. Events come out of the returned stream until the program
    /// exits ([`TerminalEvent::Exit`]) or the terminal is dropped.
    ///
    /// [`TerminalEvent::Exit`]: crate::TerminalEvent::Exit
    pub fn spawn(options: TerminalOptions) -> io::Result<(Self, TerminalEvents)> {
        let (term, listener, events) = Self::screen(&options);
        let shared = listener.0.clone();

        let (program, args) = options.command.clone().unwrap_or_else(shell::login_shell);
        let pty_options = tty::Options {
            shell: Some(tty::Shell::new(program, args)),
            working_directory: options.cwd.clone(),
            drain_on_exit: false,
            env: shell::environment(&options.env),
            // ConPTY takes one command line: arguments with spaces are quoted.
            #[cfg(windows)]
            escape_args: true,
        };
        let pty = tty::new(&pty_options, options.size.window_size(), 0)?;
        #[cfg(unix)]
        let shell_pid = pty.child().id();
        #[cfg(unix)]
        let pty_fd = OwnedFd::from(pty.file().try_clone()?);
        #[cfg(windows)]
        let shell_pid = pty.child_watcher().pid().map_or(0, |pid| pid.get());

        shared.program.set(shell_pid).ok();
        let pty = TappedPty::new(pty, options.transcript);
        // The end of the output is read when the program ends: a pane may stay for it.
        let event_loop = EventLoop::new(term.clone(), listener, pty, true, false)?;
        let sender = event_loop.channel();
        shared.sender.set(sender.clone()).ok();
        // The thread ends on Msg::Shutdown (sent on drop) or when the program exits.
        event_loop.spawn();

        let terminal = Self {
            term,
            sender: Some(sender),
            shared,
            #[cfg(unix)]
            pty: Some(pty_fd),
            shell_pid,
            parser: Mutex::default(),
        };
        Ok((terminal, events))
    }

    /// An empty screen, what listens to it, and the events that come out.
    pub(super) fn screen(
        options: &TerminalOptions,
    ) -> (Arc<FairMutex<Term<Listener>>>, Listener, TerminalEvents) {
        let (events, receiver) = mpsc::unbounded();
        let wakeup_pending = Arc::new(AtomicBool::new(false));
        let listener = Listener(Arc::new(Shared {
            events,
            wakeup_pending: wakeup_pending.clone(),
            sender: OnceLock::new(),
            palette: Mutex::new(options.palette.clone()),
            size: Mutex::new(options.size),
            exit_code: Mutex::new(None),
            program: OnceLock::new(),
            stopped: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        }));
        let config = Config {
            scrolling_history: options.scrollback,
            ..Config::default()
        };
        let term = Term::new(config, &options.size, listener.clone());
        let events = TerminalEvents {
            receiver,
            wakeup_pending,
        };
        (Arc::new(FairMutex::new(term)), listener, events)
    }

    // --- Input ---

    /// Bytes to the program as they are: answers, mouse reports.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if let Some(sender) = &self.sender
            && !bytes.is_empty()
        {
            let _ = sender.send(Msg::Input(bytes));
        }
    }

    /// Typed input (keys, text): like a key press in any terminal, it drops the selection and
    /// returns the view to the live screen.
    pub fn input(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        {
            let mut term = self.term.lock();
            term.selection = None;
            term.scroll_display(Scroll::Bottom);
        }
        self.write(bytes);
    }

    /// Pastes text: in bracketed paste mode wrapped in its markers (and without escape characters,
    /// so the text can't end the paste early); otherwise line breaks become Enter (CR).
    pub fn paste(&self, text: &str) {
        let bracketed = self
            .term
            .lock()
            .mode()
            .contains(AlacrittyMode::BRACKETED_PASTE);
        let text = if bracketed {
            format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', ""))
        } else {
            text.replace("\r\n", "\r").replace('\n', "\r")
        };
        self.input(text.into_bytes());
    }

    /// Tells the program about focus changes, if it asked (focus reporting mode).
    pub fn report_focus(&self, focused: bool) {
        if self.mode().focus_reporting {
            self.write(if focused {
                &b"\x1b[I"[..]
            } else {
                &b"\x1b[O"[..]
            });
        }
    }

    // --- Screen ---

    /// The new size of the grid; nothing happens if it is the same.
    pub fn resize(&self, size: TermSize) {
        {
            let mut current = self.shared.size.lock().unwrap();
            if *current == size {
                return;
            }
            *current = size;
        }
        self.resize_grid(size);
        if let Some(sender) = &self.sender {
            let _ = sender.send(Msg::Resize(size.window_size()));
        }
    }

    pub fn size(&self) -> TermSize {
        *self.shared.size.lock().unwrap()
    }

    /// The colors cells are resolved with (from the theme).
    pub fn set_palette(&self, palette: Palette) {
        *self.shared.palette.lock().unwrap() = palette;
    }

    pub fn mode(&self) -> TermMode {
        (*self.term.lock().mode()).into()
    }

    /// A snapshot of the visible rows.
    pub fn content(&self) -> Content {
        let palette = self.shared.palette.lock().unwrap().clone();
        let term = self.term.lock();
        let rows = term.screen_lines();
        let columns = term.columns();
        let history_size = term.history_size();
        let mode = (*term.mode()).into();
        let content = term.renderable_content();
        let display_offset = content.display_offset;
        let colors = content.colors;

        let mut cells = Vec::with_capacity(rows * columns / 4);
        for indexed in content.display_iter {
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let (fg, bg) = cell_colors(cell, &palette, colors);
            let flags = CellFlags::from_cell(cell.flags);
            let c = if cell.flags.contains(Flags::HIDDEN) {
                ' '
            } else {
                cell.c
            };
            let zerowidth = cell
                .zerowidth()
                .filter(|chars| !chars.is_empty())
                .map(<[char]>::to_vec);
            if c == ' ' && bg.is_none() && flags.is_plain() && zerowidth.is_none() {
                continue;
            }
            let row = indexed.point.line.0 + display_offset as i32;
            cells.push(RenderCell {
                row: row as usize,
                column: indexed.point.column.0,
                c,
                zerowidth,
                fg,
                bg,
                flags,
            });
        }

        // Nobody writes at the cursor of a display.
        let cursor = self.sender.as_ref().and_then(|_| {
            let point = content.cursor.point;
            let row = point.line.0 + display_offset as i32;
            let shape = match content.cursor.shape {
                AnsiCursorShape::Hidden => None,
                AnsiCursorShape::Underline => Some(CursorShape::Underline),
                AnsiCursorShape::Beam => Some(CursorShape::Beam),
                AnsiCursorShape::Block | AnsiCursorShape::HollowBlock => Some(CursorShape::Block),
            };
            shape
                .filter(|_| (0..rows as i32).contains(&row))
                .map(|shape| Cursor {
                    row: row as usize,
                    column: point.column.0,
                    shape,
                    wide: term.grid()[point].flags.contains(Flags::WIDE_CHAR),
                })
        });
        let selection = content.selection.map(|range| SelectionBounds {
            start: grid_point(range.start),
            end: grid_point(range.end),
            block: range.is_block,
        });

        Content {
            columns,
            rows,
            display_offset,
            history_size,
            cells,
            cursor,
            selection,
            mode,
        }
    }

    /// Scrolls the view through the scrollback.
    pub fn scroll(&self, delta: ScrollDelta) {
        let scroll = match delta {
            ScrollDelta::Lines(lines) => Scroll::Delta(lines),
            ScrollDelta::PageUp => Scroll::PageUp,
            ScrollDelta::PageDown => Scroll::PageDown,
            ScrollDelta::Top => Scroll::Top,
            ScrollDelta::Bottom => Scroll::Bottom,
        };
        self.term.lock().scroll_display(scroll);
    }

    /// Scrolls so that the line of `point` is visible (a search match).
    pub fn scroll_to(&self, point: GridPoint) {
        let mut term = self.term.lock();
        let point = clamp(&term, point);
        term.scroll_to_point(point);
    }

    /// Erases the scrollback (⌘K). While the shell waits for a command, the screen goes too: it is
    /// cleared here, and the shell redraws its prompt at the top on `^L` (its clear-screen key,
    /// which keeps what was typed). A running command keeps its screen; a full-screen program has
    /// no scrollback anyway.
    pub fn clear(&self) {
        if self.is_display() {
            return self.reset();
        }
        let shell_waits = self.running_process().is_none();
        let mut term = self.term.lock();
        let main_screen = !term.mode().contains(AlacrittyMode::ALT_SCREEN);
        let redraw = shell_waits && main_screen;
        if redraw {
            // Clearing the main screen scrolls its lines into the history, so it goes first.
            term.clear_screen(ClearMode::All);
        }
        term.grid_mut().clear_history();
        term.selection = None;
        drop(term);
        if redraw {
            self.write(&b"\x0c"[..]);
        }
    }

    // --- Selection ---

    /// Starts a selection at `point` (a mouse press).
    pub fn start_selection(&self, kind: SelectionKind, point: GridPoint, side: Side) {
        let mut term = self.term.lock();
        let kind = match kind {
            SelectionKind::Simple => SelectionType::Simple,
            SelectionKind::Word => SelectionType::Semantic,
            SelectionKind::Line => SelectionType::Lines,
            SelectionKind::Block => SelectionType::Block,
        };
        let point = clamp(&term, point);
        term.selection = Some(Selection::new(kind, point, side.into()));
    }

    /// Moves the free end of the selection (dragging, ⇧-click).
    pub fn update_selection(&self, point: GridPoint, side: Side) {
        let mut term = self.term.lock();
        let point = clamp(&term, point);
        if let Some(selection) = term.selection.as_mut() {
            selection.update(point, side.into());
        }
    }

    pub fn clear_selection(&self) {
        self.term.lock().selection = None;
    }

    /// Selects the scrollback and the screen.
    pub fn select_all(&self) {
        let mut term = self.term.lock();
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        let mut selection = Selection::new(SelectionType::Simple, start, GridSide::Left);
        selection.update(end, GridSide::Right);
        term.selection = Some(selection);
    }

    /// The selected text; `None` if nothing is selected.
    pub fn selection_text(&self) -> Option<String> {
        self.term
            .lock()
            .selection_to_string()
            .filter(|text| !text.is_empty())
    }

    // --- Search and links ---

    /// All matches of `query` in the scrollback and on the screen.
    pub fn search(
        &self,
        query: &str,
        options: SearchOptions,
    ) -> Result<SearchResults, SearchError> {
        search::search(&self.term.lock(), query, options)
    }

    /// The link under `point`: an OSC 8 hyperlink, a URL, or a file location in the line's text
    /// (lines wrapped by the terminal count as one).
    pub fn link_at(&self, point: GridPoint) -> Option<Link> {
        let term = self.term.lock();
        let point = clamp(&term, point);
        links::in_grid(&term, point)
    }

    // --- Processes ---

    /// The process id of the program the terminal started (the shell); 0 on a display.
    pub fn shell_pid(&self) -> u32 {
        self.shell_pid
    }

    /// The process in the foreground: the shell itself while it waits for a command.
    pub fn foreground_process(&self) -> Option<ProcessInfo> {
        #[cfg(unix)]
        let pid = process::foreground_pid(self.pty.as_ref()?.as_raw_fd())?;
        #[cfg(windows)]
        let pid = process::foreground_pid(self.shell_pid)?;
        let name = process::name(pid)?;
        Some(ProcessInfo { pid, name })
    }

    /// The command running in the shell, if any: closing the terminal would kill it.
    pub fn running_process(&self) -> Option<ProcessInfo> {
        self.foreground_process()
            .filter(|process| process.pid != self.shell_pid)
    }

    /// The command running in the shell with its arguments ("cargo run"), for a question about it; its name where the
    /// system doesn't tell them.
    pub fn running_command(&self) -> Option<String> {
        let process = self.running_process()?;
        Some(process::command_line(process.pid).unwrap_or(process.name))
    }

    /// The shell's current directory (it follows `cd`).
    pub fn cwd(&self) -> Option<PathBuf> {
        (!self.is_display())
            .then(|| process::cwd(self.shell_pid))
            .flatten()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(Msg::Shutdown);
        }
    }
}
