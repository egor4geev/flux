//! A terminal on screen: one shell session ([`flux_term::Terminal`]) with its keyboard, IME,
//! mouse, clipboard, and drawing ([`TerminalElement`]).
//!
//! The panes of a terminal tab are `TerminalView`s ([`crate::terminal::group`]). The search bar and
//! the ⌘-links are separate modules that keep their state here: [`crate::terminal::search`],
//! [`crate::terminal::links`].
//!
//! Keys: a bound action wins (⌘C, ⌘V, ⌘F, ⌘W, the window's shortcuts); other keys that aren't
//! text are encoded by [`flux_term::keys`] in `on_key_down`; text, including what Option types and
//! IME compositions, arrives through the input handler and is written as UTF-8. On Windows Ctrl and
//! a letter go to the program over the window's keys ([`program_keys`]), Ctrl+C copies a selection
//! ([`copies_selection`]) and Ctrl+V pastes, as in the system's terminal.
//!
//! The mouse: when the program asked for mouse reports (vim with `mouse=a`, htop) presses, drags,
//! and the wheel go to it ([`flux_term::mouse`]); ⇧ keeps the mouse for selection. Otherwise a drag
//! selects (a double click — words, a triple click — lines, ⌥ — a rectangle, ⇧-click extends),
//! dragging past the top or bottom edge scrolls, the wheel scrolls the scrollback (on the alternate
//! screen of `less` or `man` it sends arrow keys), the right button opens a menu.
//!
//! A terminal runs the user's shell, or a command a plugin started ([`SpawnSpec`], part 8.2): then
//! it may keep a title of its own and its pane when the command ends, with a line about how it
//! ended, as the Run tool window of JetBrains IDEs.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_term::keys::{self, Modifiers};
use flux_term::mouse::{self, MouseAction};
use flux_term::{Palette, Rgb, ScrollDelta, Terminal, TerminalEvent, TerminalOptions};
use futures::StreamExt;
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, DismissEvent, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, Hsla, KeyBinding, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, NoAction, Pixels, Point, Render,
    ScrollWheelEvent, SharedString, Subscription, Task, UTF16Selection, Window, actions, div,
    prelude::*, px,
};

use crate::base::context_menu::ContextMenu;
use crate::base::find_bar;
use crate::base::icons::{IconName, icon};
use crate::base::keymap::KeyOs;
use crate::base::theme::{self, Theme};
use crate::base::ui;
use crate::i18n::{tr, trf};
use crate::terminal::element::{TerminalElement, TerminalLayout};

actions!(
    terminal,
    [
        Copy,
        Paste,
        SelectAll,
        Clear,
        ScrollPageUp,
        ScrollPageDown,
        ScrollToTop,
        ScrollToBottom,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("Terminal");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-k", Clear, context),
            KeyBinding::new("shift-pageup", ScrollPageUp, context),
            KeyBinding::new("shift-pagedown", ScrollPageDown, context),
            KeyBinding::new("cmd-home", ScrollToTop, context),
            KeyBinding::new("cmd-end", ScrollToBottom, context),
        ],
    );
    // These are the system's keys already.
    let os = KeyOs::current();
    cx.bind_keys(
        program_keys(os)
            .iter()
            .map(|keys| KeyBinding::new(keys, NoAction, context)),
    );
    if os == KeyOs::Windows {
        cx.bind_keys([KeyBinding::new("ctrl-shift-f", find_bar::Deploy, context)]);
    }
}

/// The keys the terminal leaves to its program over the window's bindings. On Windows Ctrl and a
/// letter, as ⌃ on macOS: the window's Ctrl+K (commit), Ctrl+T (update), Ctrl+R (replace) are ^K,
/// ^T, ^R here, as in the system's terminal — except Ctrl+V, which pastes; the terminal's find is
/// Ctrl+Shift+F then. None on macOS: the window's keys are ⌘ there.
fn program_keys(os: KeyOs) -> Vec<String> {
    match os {
        KeyOs::Mac => Vec::new(),
        KeyOs::Windows => ('a'..='z')
            .filter(|letter| *letter != 'v')
            .map(|letter| format!("ctrl-{letter}"))
            .collect(),
    }
}

/// Whether `keystroke` copies the selection, when there is one, instead of going to the program:
/// Ctrl+C on Windows, as in the system's terminal (without a selection it's ^C); on macOS ⌘C is
/// bound to [`Copy`] and ⌃C is always the program's.
fn copies_selection(os: KeyOs, keystroke: &gpui::Keystroke) -> bool {
    os == KeyOs::Windows
        && keystroke.key == "c"
        && keystroke.modifiers == gpui::Modifiers::control()
}

/// How long the process name and directory may lag behind: they are re-read at most this often
/// while output is coming.
const PROCESS_REFRESH: Duration = Duration::from_millis(250);
/// A shell that fails this soon after starting keeps its pane, so its error can be read (a broken
/// profile, a missing shell); later exits close the pane at once.
const EARLY_EXIT: Duration = Duration::from_secs(1);
/// How often a selection dragged past the top or bottom edge scrolls, and how many lines a step
/// may take at most (the farther the pointer, the faster).
const AUTOSCROLL_INTERVAL: Duration = Duration::from_millis(50);
const AUTOSCROLL_MAX_LINES: i32 = 8;
/// One wheel event sends at most this many wheel reports to a program.
const MAX_WHEEL_REPORTS: u32 = 10;

/// Where a ⌘-click in the output leads, already checked against the filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalLink {
    /// A file, with the 1-based line and column if the output had them.
    File {
        path: PathBuf,
        line: Option<u32>,
        column: Option<u32>,
    },
    Directory(PathBuf),
    Url(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalViewEvent {
    /// The tab label may have changed: the title, the foreground process, the directory.
    TitleChanged,
    /// The bell rang (BEL).
    Bell,
    /// The shell exited: the pane goes away.
    Exited,
    /// The program ended, with its exit code (none — a signal): a plugin that started it hears of
    /// it. Comes before `Exited`; a pane that stays ([`SpawnSpec::keep_on_exit`]) gets only this.
    ProcessEnded(Option<i32>),
    /// ⌘-click on a link in the output.
    OpenLink(TerminalLink),
    /// Focus came into this terminal: its group makes it the active pane.
    Focused,
}

/// The right-click menu and where it was opened.
struct Menu {
    menu: Entity<ContextMenu>,
    position: Point<Pixels>,
    _subscriptions: [Subscription; 2],
}

/// A jump through the scrollback gliding there (`crate::base::motion::SCROLL`): ⇧PgUp/PgDn, ⌘Home/End,
/// the next match. The view steps through the lines on the way, the grid drawn the rest of a line
/// off in between. Output and typing never glide: new output keeps the view on its lines (the
/// glide goes on to the same lines), typing (the live screen) and the wheel end it.
struct ScrollGlide {
    /// Display offsets (lines back from the live screen): where the screen was, where it goes.
    from: f32,
    to: usize,
    since: Instant,
    /// The display offset the glide set last.
    last: usize,
}

impl ScrollGlide {
    /// Where the screen is now, in lines back.
    fn position(&self) -> f32 {
        let (t, done) = crate::base::motion::SCROLL.at(self.since.elapsed());
        if done {
            self.to as f32
        } else {
            crate::base::motion::lerp(self.from, self.to as f32, t)
        }
    }
}

/// How a terminal starts: the user's shell by default; a plugin's terminal (part 8.2) also gets a
/// command, more environment, a title, its pane kept after the end, and its owner.
#[derive(Debug, Clone, Default)]
pub struct SpawnSpec {
    /// The program and its arguments; none — the user's login shell.
    pub command: Option<(String, Vec<String>)>,
    pub cwd: Option<PathBuf>,
    /// Added to the environment.
    pub env: Vec<(String, String)>,
    /// The tab's label instead of the foreground process.
    pub title: Option<SharedString>,
    /// The pane stays when its program ends, with a line about how it ended (a command's output is
    /// what the user wants to read) instead of closing.
    pub keep_on_exit: bool,
    /// The plugin that opened it: it may type into it, show and close it, and hears when it ends.
    pub plugin: Option<Arc<str>>,
}

/// One terminal session on screen.
pub struct TerminalView {
    pub(crate) terminal: Terminal,
    pub(crate) focus_handle: FocusHandle,
    /// The project root: relative paths in the output are also looked up there (links).
    pub(crate) root: Option<PathBuf>,
    /// The title the program set (OSC 0, 2), if any.
    pub(crate) title: Option<String>,
    /// The foreground process ("zsh", "cargo") and the shell's directory, re-read as output comes.
    pub(crate) process_name: Option<String>,
    pub(crate) cwd: Option<PathBuf>,
    /// The shell has exited (with its code, if it exited normally).
    pub(crate) exited: Option<Option<i32>>,
    /// The plugin that opened the terminal (part 8.2); none for the user's own terminals and once
    /// the plugin stops.
    pub(crate) plugin: Option<Arc<str>>,
    /// The pane stays when the program ends ([`SpawnSpec::keep_on_exit`]).
    keep_on_exit: bool,
    /// The tab's label set by whoever opened it, instead of the foreground process.
    fixed_title: Option<SharedString>,
    /// The geometry of the last frame: the mouse and the IME map points to cells with it.
    pub(crate) layout: Option<TerminalLayout>,
    /// An IME composition in progress, drawn at the cursor until it is committed.
    pub(crate) marked_text: Option<String>,
    /// Blink phase: the cursor is currently drawn.
    pub(crate) cursor_visible: bool,
    blink_task: Option<Task<()>>,
    /// A mouse selection is being dragged.
    selecting: bool,
    /// The pointer while a selection is dragged: dragging past an edge keeps scrolling from it.
    drag_position: Option<Point<Pixels>>,
    autoscroll: Option<Task<()>>,
    /// A button whose press went to the program: its motion and release go there too.
    reported_button: Option<mouse::MouseButton>,
    /// The cell of the last motion report: motion is reported once per cell, not per pixel.
    reported_cell: Option<(usize, usize)>,
    /// Wheel lines not scrolled yet: a trackpad moves by fractions of a line.
    scroll_remainder: f32,
    /// A jump through the scrollback gliding there (⇧PgUp/PgDn, ⌘Home/End, the next match).
    scroll_glide: Option<ScrollGlide>,
    menu: Option<Menu>,
    /// Search in the output: the bar and the matches the element draws.
    pub(crate) search: crate::terminal::search::SearchState,
    /// ⌘-links: the link under the mouse while ⌘ is held is underlined by the element.
    pub(crate) links: crate::terminal::links::LinkState,
    started: Instant,
    process_refresh: Option<Task<()>>,
    _events: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TerminalViewEvent> for TerminalView {}

impl TerminalView {
    /// Starts the user's shell in `cwd` (the project root, or the directory of the pane being
    /// split). `root` is the project, where relative paths in the output are also looked up.
    pub fn spawn(
        cwd: Option<PathBuf>,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut App,
    ) -> std::io::Result<Entity<Self>> {
        let spec = SpawnSpec {
            cwd,
            ..SpawnSpec::default()
        };
        Self::spawn_with(spec, root, window, cx)
    }

    /// Starts what `spec` says: the user's shell or a command, in its directory, with its
    /// environment.
    pub fn spawn_with(
        spec: SpawnSpec,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut App,
    ) -> std::io::Result<Entity<Self>> {
        let SpawnSpec {
            command,
            cwd,
            env,
            title,
            keep_on_exit,
            plugin,
        } = spec;
        let options = TerminalOptions {
            command,
            cwd: cwd.clone(),
            env,
            palette: palette(Theme::get(cx)),
            ..TerminalOptions::default()
        };
        let (terminal, events) = Terminal::spawn(options)?;
        Ok(cx.new(|cx: &mut Context<Self>| {
            let events_task = cx.spawn(async move |this, cx| {
                let mut events = events;
                while let Some(event) = events.next().await {
                    let handled = this.update(cx, |this, cx| this.handle_event(event, cx));
                    if handled.is_err() {
                        break;
                    }
                }
            });
            let focus_handle = cx.focus_handle();
            let subscriptions = vec![
                cx.on_focus(&focus_handle, window, |this, window, cx| {
                    this.terminal.report_focus(true);
                    this.restart_blink(window, cx);
                    cx.emit(TerminalViewEvent::Focused);
                }),
                cx.on_blur(&focus_handle, window, |this, window, cx| {
                    this.terminal.report_focus(false);
                    this.restart_blink(window, cx);
                }),
                cx.observe_window_activation(window, Self::restart_blink),
                cx.observe_global::<Theme>(|this, cx| {
                    this.terminal.set_palette(palette(Theme::get(cx)));
                    cx.notify();
                }),
            ];
            Self {
                terminal,
                focus_handle,
                root,
                title: None,
                process_name: None,
                cwd,
                exited: None,
                plugin,
                keep_on_exit,
                fixed_title: title,
                layout: None,
                marked_text: None,
                cursor_visible: true,
                blink_task: None,
                selecting: false,
                drag_position: None,
                autoscroll: None,
                reported_button: None,
                reported_cell: None,
                scroll_remainder: 0.,
                scroll_glide: None,
                menu: None,
                search: Default::default(),
                links: Default::default(),
                started: Instant::now(),
                process_refresh: None,
                _events: events_task,
                _subscriptions: subscriptions,
            }
        }))
    }

    /// The tab label: the title it was opened with, else the foreground process, else the
    /// program's title, else "Terminal".
    pub fn label(&self) -> SharedString {
        if let Some(title) = &self.fixed_title {
            return title.clone();
        }
        self.process_name
            .clone()
            .or_else(|| self.title.clone())
            .unwrap_or_else(|| tr("Terminal").to_string())
            .into()
    }

    /// The command running in the shell (closing the terminal would kill it), by name.
    pub fn running_process(&self) -> Option<String> {
        if self.exited.is_some() {
            return None;
        }
        self.terminal.running_process().map(|process| process.name)
    }

    /// The shell's current directory: a split opens there.
    pub fn cwd(&self) -> Option<PathBuf> {
        self.terminal.cwd().or_else(|| self.cwd.clone())
    }

    fn handle_event(&mut self, event: TerminalEvent, cx: &mut Context<Self>) {
        match event {
            TerminalEvent::Wakeup => {
                self.schedule_process_refresh(cx);
                crate::terminal::search::output_changed(self, cx);
                cx.notify();
            }
            TerminalEvent::Title(title) => {
                self.title = title;
                cx.emit(TerminalViewEvent::TitleChanged);
            }
            TerminalEvent::Bell => cx.emit(TerminalViewEvent::Bell),
            TerminalEvent::Clipboard(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text))
            }
            TerminalEvent::Exit(code) => {
                self.exited = Some(code);
                self.blink_task = None;
                self.autoscroll = None;
                cx.emit(TerminalViewEvent::ProcessEnded(code));
                let failed = code != Some(0);
                // A pane kept for its output, or a failure right after the start, stays with a
                // note; otherwise the pane closes.
                if !self.keep_on_exit && !(failed && self.started.elapsed() < EARLY_EXIT) {
                    cx.emit(TerminalViewEvent::Exited);
                }
                cx.notify();
            }
        }
    }

    /// Re-reads the foreground process and the directory a little after output: at most once per
    /// [`PROCESS_REFRESH`], and always after the last burst.
    fn schedule_process_refresh(&mut self, cx: &mut Context<Self>) {
        if self.process_refresh.is_some() {
            return;
        }
        self.process_refresh = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PROCESS_REFRESH).await;
            this.update(cx, |this, cx| {
                this.process_refresh = None;
                this.refresh_process_info(cx);
            })
            .ok();
        }));
    }

    fn refresh_process_info(&mut self, cx: &mut Context<Self>) {
        if self.exited.is_some() {
            return;
        }
        let name = self
            .terminal
            .foreground_process()
            .map(|process| process.name);
        let cwd = self.terminal.cwd().or_else(|| self.cwd.clone());
        if name != self.process_name || cwd != self.cwd {
            self.process_name = name;
            self.cwd = cwd;
            cx.emit(TerminalViewEvent::TitleChanged);
        }
    }

    // --- Keyboard and clipboard ---

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Keys typed into the search bar (inside the view) are not for the program.
        if !self.focus_handle.is_focused(window) {
            return;
        }
        let keystroke = &event.keystroke;
        if copies_selection(KeyOs::current(), keystroke)
            && let Some(text) = self.terminal.selection_text()
        {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            // The selection goes, so the next Ctrl+C interrupts the program.
            self.terminal.clear_selection();
            cx.notify();
            cx.stop_propagation();
            return;
        }
        let modifiers = key_modifiers(&keystroke.modifiers);
        if let Some(bytes) = keys::encode(&keystroke.key, modifiers, self.terminal.mode()) {
            self.terminal.input(bytes);
            self.typed(cx);
            cx.stop_propagation();
        }
    }

    /// Types text as if the user did (a plugin's `send-text`); `false` once the program has ended.
    pub(crate) fn send_text(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if self.exited.is_some() {
            return false;
        }
        self.terminal.input(text.as_bytes().to_vec());
        self.typed(cx);
        true
    }

    /// After input: the cursor is shown at once and the selection is gone.
    fn typed(&mut self, cx: &mut Context<Self>) {
        self.selecting = false;
        self.pause_blink(cx);
        cx.notify();
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.terminal.selection_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.terminal.paste(&text);
            self.typed(cx);
        }
    }

    /// Scrolls by hand (the wheel): at once — a glide under way ends where it is.
    fn scroll(&mut self, delta: ScrollDelta, cx: &mut Context<Self>) {
        self.scroll_glide = None;
        self.terminal.scroll(delta);
        cx.notify();
    }

    /// A jump through the scrollback (⇧PgUp/PgDn, ⌘Home/End, the next match): `jump` takes the view
    /// there at once, and the screen glides there ([`ScrollGlide`]) — from where it is drawn.
    pub(crate) fn glide_scroll(&mut self, jump: impl FnOnce(&Terminal), cx: &mut Context<Self>) {
        let mut offset = self.terminal.content().display_offset;
        let from = match self.scroll_glide.take() {
            // A glide under way: the next jump starts at its end, the screen from where it is.
            Some(glide) if glide.last == offset => {
                self.terminal
                    .scroll(ScrollDelta::Lines(glide.to as i32 - offset as i32));
                offset = glide.to;
                glide.position()
            }
            _ => offset as f32,
        };
        jump(&self.terminal);
        let to = self.terminal.content().display_offset;
        if crate::base::motion::enabled() && to != offset && (to as f32 - from).abs() >= 1. {
            // Back to where the screen is; the frames take it on line by line.
            let start = from.round().max(0.) as usize;
            self.terminal
                .scroll(ScrollDelta::Lines(start as i32 - to as i32));
            self.scroll_glide = Some(ScrollGlide {
                from,
                to,
                since: Instant::now(),
                last: start,
            });
        }
        cx.notify();
    }

    /// The view was moved at once (a search as the query is typed): a glide under way ends.
    pub(crate) fn stop_scroll_glide(&mut self) {
        self.scroll_glide = None;
    }

    /// This frame's step of a glide: the view moves to the line it passes, and the grid is drawn
    /// the rest of a line off — how far down, in lines. Asks for the next frame until it ends.
    fn step_scroll_glide(&mut self, window: &mut Window) -> Option<f32> {
        let glide = self.scroll_glide.as_mut()?;
        let actual = self.terminal.content().display_offset;
        if actual != glide.last {
            if actual == 0 {
                // Back on the live screen (typing): the glide ends.
                self.scroll_glide = None;
                return None;
            }
            // New output kept the view on its lines (the history grew under it): on to the same
            // lines.
            let shift = actual as f32 - glide.last as f32;
            glide.from += shift;
            glide.to = (glide.to as f32 + shift).max(0.) as usize;
            glide.last = actual;
        }
        let done = !crate::base::motion::running(glide.since, crate::base::motion::SCROLL);
        let position = glide.position();
        let line = position.round().max(0.) as usize;
        if line != glide.last {
            self.terminal
                .scroll(ScrollDelta::Lines(line as i32 - glide.last as i32));
            glide.last = line;
        }
        if done {
            self.scroll_glide = None;
            return None;
        }
        window.request_animation_frame();
        Some(position - line as f32)
    }

    // --- Mouse ---

    /// Sends a mouse event to the program if it takes the mouse (vim with `mouse=a`, htop, tmux).
    /// `false` — the terminal handles the event itself.
    fn report_mouse(
        &mut self,
        button: Option<mouse::MouseButton>,
        action: MouseAction,
        position: Point<Pixels>,
        modifiers: &gpui::Modifiers,
    ) -> bool {
        let Some(layout) = self.layout else {
            return false;
        };
        let (row, column) = layout.viewport_cell(position);
        let event = mouse::MouseEvent {
            button,
            action,
            column,
            row,
            modifiers: key_modifiers(modifiers),
        };
        let mode = self.terminal.mode();
        if !mouse::is_reported(&event, mode) {
            return false;
        }
        if action == MouseAction::Move {
            if self.reported_cell == Some((row, column)) {
                return true;
            }
            self.reported_cell = Some((row, column));
        }
        if let Some(bytes) = mouse::encode(&event, mode) {
            self.terminal.write(bytes);
        }
        true
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        if event.button == MouseButton::Left
            && crate::terminal::links::cmd_click(self, event, window, cx)
        {
            return;
        }
        let Some(button) = term_button(event.button) else {
            return;
        };
        if self.report_mouse(
            Some(button),
            MouseAction::Press,
            event.position,
            &event.modifiers,
        ) {
            self.reported_button = Some(button);
            return;
        }
        match event.button {
            MouseButton::Left => self.start_selection(event, cx),
            MouseButton::Right => self.open_menu(event.position, window, cx),
            _ => {}
        }
    }

    fn start_selection(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(layout) = self.layout else {
            return;
        };
        let (point, side) = layout.grid_point(event.position);
        let kind = match event.click_count {
            2 => flux_term::SelectionKind::Word,
            3.. => flux_term::SelectionKind::Line,
            _ if event.modifiers.alt => flux_term::SelectionKind::Block,
            _ => flux_term::SelectionKind::Simple,
        };
        if event.modifiers.shift && event.click_count == 1 {
            self.terminal.update_selection(point, side);
        } else {
            self.terminal.start_selection(kind, point, side);
        }
        self.selecting = true;
        self.drag_position = Some(event.position);
        cx.notify();
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        crate::terminal::links::mouse_moved(self, event, window, cx);
        if let Some(button) = self.reported_button {
            // A drag with a button the program got: the motion is its too.
            self.report_mouse(
                Some(button),
                MouseAction::Move,
                event.position,
                &event.modifiers,
            );
            return;
        }
        if event.pressed_button.is_none()
            && self.report_mouse(None, MouseAction::Move, event.position, &event.modifiers)
        {
            return;
        }
        if !self.selecting || event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            self.autoscroll = None;
            return;
        }
        let Some(layout) = self.layout else {
            return;
        };
        self.drag_position = Some(event.position);
        let (point, side) = layout.grid_point(event.position);
        self.terminal.update_selection(point, side);
        if layout.rows_outside(event.position) != 0 {
            self.start_autoscroll(cx);
        } else {
            self.autoscroll = None;
        }
        cx.notify();
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(button) = self.reported_button
            && term_button(event.button) == Some(button)
        {
            self.report_mouse(
                Some(button),
                MouseAction::Release,
                event.position,
                &event.modifiers,
            );
            self.reported_button = None;
            self.reported_cell = None;
            return;
        }
        if event.button != MouseButton::Left || !self.selecting {
            return;
        }
        self.selecting = false;
        self.autoscroll = None;
        self.drag_position = None;
        // A click without a drag leaves an empty selection: nothing to keep.
        if self.terminal.selection_text().is_none() {
            self.terminal.clear_selection();
        }
        cx.notify();
    }

    /// The selection is dragged past the top or bottom edge: the view keeps scrolling and the
    /// selection follows until the pointer comes back or the button is released.
    fn start_autoscroll(&mut self, cx: &mut Context<Self>) {
        if self.autoscroll.is_some() {
            return;
        }
        self.autoscroll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(AUTOSCROLL_INTERVAL).await;
                let more = this
                    .update(cx, |this, cx| this.autoscroll_step(cx))
                    .unwrap_or(false);
                if !more {
                    break;
                }
            }
        }));
    }

    fn autoscroll_step(&mut self, cx: &mut Context<Self>) -> bool {
        let (Some(layout), Some(position)) = (self.layout, self.drag_position) else {
            return false;
        };
        let outside = layout.rows_outside(position);
        if !self.selecting || outside == 0 {
            self.autoscroll = None;
            return false;
        }
        // The selection reaches the edge row first, then the view moves on: up into the history
        // above the top edge, down below the bottom one.
        let (point, side) = layout.grid_point(position);
        self.terminal.update_selection(point, side);
        let lines = outside.clamp(-AUTOSCROLL_MAX_LINES, AUTOSCROLL_MAX_LINES);
        self.terminal.scroll(ScrollDelta::Lines(-lines));
        cx.notify();
        true
    }

    fn scroll_wheel(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let line_height = px(theme::TERMINAL_LINE_HEIGHT);
        let delta = event.delta.pixel_delta(line_height);
        self.scroll_remainder += f32::from(delta.y) / theme::TERMINAL_LINE_HEIGHT;
        let lines = self.scroll_remainder.trunc() as i32;
        if lines == 0 {
            return;
        }
        self.scroll_remainder -= lines as f32;
        // Positive is up: away from the live screen.
        let button = if lines > 0 {
            mouse::MouseButton::WheelUp
        } else {
            mouse::MouseButton::WheelDown
        };
        if self.report_mouse(
            Some(button),
            MouseAction::Press,
            event.position,
            &event.modifiers,
        ) {
            for _ in 1..lines.unsigned_abs().min(MAX_WHEEL_REPORTS) {
                self.report_mouse(
                    Some(button),
                    MouseAction::Press,
                    event.position,
                    &event.modifiers,
                );
            }
            return;
        }
        if let Some(bytes) = mouse::alternate_scroll(lines, self.terminal.mode()) {
            self.terminal.write(bytes);
            return;
        }
        self.scroll(ScrollDelta::Lines(lines), cx);
    }

    // --- Context menu ---

    fn open_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let has_selection = self.terminal.selection_text().is_some();
        let can_paste = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .is_some_and(|text| !text.is_empty());
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(has_selection, tr("Copy"), Copy)
                .entry_if(can_paste, tr("Paste"), Paste)
                .entry(tr("Select All"), SelectAll)
                .entry(tr("Clear"), Clear)
                .separator()
                .entry(tr("Split Right"), crate::terminal::group::SplitRight)
                .entry(tr("Split Down"), crate::terminal::group::SplitDown)
                .separator()
                .entry(tr("Close"), crate::terminal::group::ClosePane)
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// Closes the menu (if it is still the same one); focus returns to the terminal if the menu had
    /// it.
    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    // --- Cursor blinking ---

    /// Called when focus or window activity changes: the cursor is shown at once, and the blink
    /// timer runs only while the terminal is focused and the window is active.
    fn restart_blink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let blinking = self.focus_handle.is_focused(window)
            && window.is_window_active()
            && self.exited.is_none();
        self.cursor_visible = true;
        self.blink_task = theme::CURSOR_BLINK
            .filter(|_| blinking)
            .map(|period| Self::blink(period, cx));
        cx.notify();
    }

    /// Input: the cursor is shown at once; the next blink comes after a full period.
    fn pause_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        if self.blink_task.is_some()
            && let Some(period) = theme::CURSOR_BLINK
        {
            self.blink_task = Some(Self::blink(period, cx));
        }
    }

    fn blink(period: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(period).await;
                let toggled = this.update(cx, |this, cx| {
                    this.cursor_visible = !this.cursor_visible;
                    cx.notify();
                });
                if toggled.is_err() {
                    break;
                }
            }
        })
    }

    // --- Display ---

    /// Under the output of a shell that failed right after starting: why the pane stayed, and how
    /// to close it. A pane kept for a command's output says how the command ended, as JetBrains'
    /// Run window does ("Process finished with exit code 0").
    fn render_exit_note(&self, window: &Window, cx: &Context<Self>) -> Option<impl IntoElement> {
        let code = self.exited?;
        let ui = Theme::ui(cx);
        let (message, tone, glyph) = match (self.keep_on_exit, code) {
            (true, Some(0)) => (
                trf("Process finished with exit code {0}", &[&0]),
                ui.success,
                IconName::CheckCircle,
            ),
            (true, Some(code)) => (
                trf("Process finished with exit code {0}", &[&code]),
                ui.warning,
                IconName::Warning,
            ),
            (true, None) => (
                tr("Process terminated").to_string(),
                ui.warning,
                IconName::Warning,
            ),
            (false, Some(code)) => (
                trf("The shell exited with code {0}", &[&code]),
                ui.warning,
                IconName::Warning,
            ),
            (false, None) => (
                tr("The shell was terminated").to_string(),
                ui.warning,
                IconName::Warning,
            ),
        };
        let keys = ui::shortcut_in(
            &crate::terminal::group::ClosePane,
            &self.focus_handle,
            window,
            cx,
        );
        Some(
            div()
                .flex_none()
                .mx_2()
                .mb_1p5()
                .px_2()
                .h(px(28.))
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ui::RADIUS_SM))
                .bg(gpui::Hsla { a: 0.12, ..tone })
                .font_family(theme::UI_FONT)
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.foreground)
                .child(icon(glyph, tone).size(px(13.)))
                .child(div().flex_1().min_w_0().truncate().child(message))
                .children(keys.map(|keys| ui::hint_bar(&[(keys.as_ref(), tr("Close"))], ui))),
        )
    }
}

fn key_modifiers(modifiers: &gpui::Modifiers) -> Modifiers {
    Modifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        command: modifiers.platform,
    }
}

fn term_button(button: MouseButton) -> Option<mouse::MouseButton> {
    match button {
        MouseButton::Left => Some(mouse::MouseButton::Left),
        MouseButton::Middle => Some(mouse::MouseButton::Middle),
        MouseButton::Right => Some(mouse::MouseButton::Right),
        MouseButton::Navigate(_) => None,
    }
}

/// The terminal's palette from the theme (alpha dropped).
pub(crate) fn palette(theme: &Theme) -> Palette {
    let colors = &theme.terminal;
    Palette {
        foreground: rgb(colors.foreground),
        background: rgb(colors.background),
        cursor: rgb(colors.cursor),
        ansi: colors.ansi.map(rgb),
    }
}

fn rgb(color: Hsla) -> Rgb {
    let rgba = color.to_rgb();
    let channel = |c: f32| (c * 255.).round().clamp(0., 255.) as u8;
    Rgb::new(channel(rgba.r), channel(rgba.g), channel(rgba.b))
}

/// The IME sees an empty line: the terminal's text isn't editable, compositions are drawn at the
/// cursor and committed text is written to the program.
impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_text
            .as_ref()
            .map(|text| 0..text.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked_text = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        if !text.is_empty() {
            self.terminal.input(text.as_bytes().to_vec());
        }
        self.typed(cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = (!text.is_empty()).then(|| text.to_string());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.layout?.cursor_bounds()
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A program that takes the mouse gets an arrow, as in other terminals; ⌘ over a link — a hand.
        let takes_mouse = self
            .layout
            .is_some_and(|layout| layout.mode.mouse != flux_term::MouseMode::None);
        let pointer = if self.links.hovered.is_some() {
            CursorStyle::PointingHand
        } else if takes_mouse {
            CursorStyle::Arrow
        } else {
            CursorStyle::IBeam
        };
        // A glide through the scrollback: the grid drawn the rest of a line off (paint only).
        let glide = self.step_scroll_glide(window).map(|lines| {
            let line_height = self
                .layout
                .map_or(px(theme::TERMINAL_LINE_HEIGHT), |layout| layout.line_height);
            line_height * lines
        });
        div()
            .key_context("Terminal")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::key_down))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.terminal.select_all();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Clear, _, cx| {
                this.terminal.clear();
                cx.notify();
            }))
            // Jumps through the scrollback glide there (`ScrollGlide`).
            .on_action(cx.listener(|this, _: &ScrollPageUp, _, cx| {
                this.glide_scroll(|terminal| terminal.scroll(ScrollDelta::PageUp), cx)
            }))
            .on_action(cx.listener(|this, _: &ScrollPageDown, _, cx| {
                this.glide_scroll(|terminal| terminal.scroll(ScrollDelta::PageDown), cx)
            }))
            .on_action(cx.listener(|this, _: &ScrollToTop, _, cx| {
                this.glide_scroll(|terminal| terminal.scroll(ScrollDelta::Top), cx)
            }))
            .on_action(cx.listener(|this, _: &ScrollToBottom, _, cx| {
                this.glide_scroll(|terminal| terminal.scroll(ScrollDelta::Bottom), cx)
            }))
            .map(|root| crate::terminal::search::actions(root, cx))
            .children(crate::terminal::search::render_bar(self, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px_2()
                    .py_1()
                    .overflow_hidden()
                    .cursor(pointer)
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
                    .on_mouse_move(cx.listener(Self::mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::mouse_up))
                    .on_mouse_up(MouseButton::Middle, cx.listener(Self::mouse_up))
                    // A drag released outside the terminal still ends there.
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_mouse_up_out(MouseButton::Right, cx.listener(Self::mouse_up))
                    .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::mouse_up))
                    .on_scroll_wheel(cx.listener(Self::scroll_wheel))
                    .on_modifiers_changed(cx.listener(|this, event, window, cx| {
                        crate::terminal::links::modifiers_changed(this, event, window, cx)
                    }))
                    .child(
                        div()
                            .size_full()
                            .when_some(glide, |grid, y| grid.transform_translate(px(0.), y))
                            .child(TerminalElement::new(cx.entity())),
                    ),
            )
            .children(self.render_exit_note(window, cx))
            .child(ContextMenu::slot(
                "terminal-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keystroke(text: &str) -> gpui::Keystroke {
        gpui::Keystroke::parse(text).unwrap()
    }

    /// Windows: Ctrl+C copies a selection; Ctrl+Shift+C is bound to Copy, ⌃C on macOS is the
    /// program's.
    #[test]
    fn ctrl_c_copies_a_selection_on_windows_only() {
        assert!(copies_selection(KeyOs::Windows, &keystroke("ctrl-c")));
        assert!(!copies_selection(
            KeyOs::Windows,
            &keystroke("ctrl-shift-c")
        ));
        assert!(!copies_selection(KeyOs::Windows, &keystroke("ctrl-x")));
        assert!(!copies_selection(KeyOs::Mac, &keystroke("ctrl-c")));
    }

    /// Windows: Ctrl and a letter go to the program over the window's keys, except Ctrl+V (paste).
    #[test]
    fn ctrl_letters_belong_to_the_program_on_windows() {
        let keys = program_keys(KeyOs::Windows);
        assert!(keys.contains(&"ctrl-c".to_string()));
        assert!(keys.contains(&"ctrl-k".to_string()));
        assert!(keys.contains(&"ctrl-w".to_string()));
        assert!(!keys.contains(&"ctrl-v".to_string()));
        assert_eq!(keys.len(), 25);
        assert!(program_keys(KeyOs::Mac).is_empty());
        let paste = crate::base::keymap::windows_keys("terminal::Paste", "cmd-v");
        assert_eq!(paste, ["ctrl-v", "ctrl-shift-v"]);
        assert_eq!(
            crate::base::keymap::windows_keys("terminal::Copy", "cmd-c"),
            ["ctrl-shift-c"]
        );
    }
}
