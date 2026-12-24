use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use flux_term::{Terminal, mouse};
use gpui::{FocusHandle, Pixels, Point, SharedString, Subscription, Task};

use crate::api::SpawnSpec;
use crate::ui::element::TerminalLayout;
use crate::ui::view::{Menu, ScrollGlide};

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
    ///
    /// [`SpawnSpec::keep_on_exit`]: crate::api::SpawnSpec::keep_on_exit
    pub(in crate::ui::view) keep_on_exit: bool,
    /// How it was started: Restart starts it so again.
    pub(in crate::ui::view) spec: SpawnSpec,
    /// Why the last Restart failed.
    pub(in crate::ui::view) restart_error: Option<SharedString>,
    /// The tab has other panes (set by the group).
    pub(in crate::ui::view) in_split: bool,
    /// A command runs in the shell, as last read with `process_name`.
    pub(in crate::ui::view) running: bool,
    /// The tab's label set by whoever opened it, instead of the foreground process.
    pub(in crate::ui::view) fixed_title: Option<SharedString>,
    /// The geometry of the last frame: the mouse and the IME map points to cells with it.
    pub(crate) layout: Option<TerminalLayout>,
    /// An IME composition in progress, drawn at the cursor until it is committed.
    pub(crate) marked_text: Option<String>,
    /// Blink phase: the cursor is currently drawn.
    pub(crate) cursor_visible: bool,
    pub(in crate::ui::view) blink_task: Option<Task<()>>,
    /// A mouse selection is being dragged.
    pub(in crate::ui::view) selecting: bool,
    /// The pointer while a selection is dragged: dragging past an edge keeps scrolling from it.
    pub(in crate::ui::view) drag_position: Option<Point<Pixels>>,
    pub(in crate::ui::view) autoscroll: Option<Task<()>>,
    /// A button whose press went to the program: its motion and release go there too.
    pub(in crate::ui::view) reported_button: Option<mouse::MouseButton>,
    /// The cell of the last motion report: motion is reported once per cell, not per pixel.
    pub(in crate::ui::view) reported_cell: Option<(usize, usize)>,
    /// Wheel lines not scrolled yet: a trackpad moves by fractions of a line.
    pub(in crate::ui::view) scroll_remainder: f32,
    /// A jump through the scrollback gliding there (⇧PgUp/PgDn, ⌘Home/End, the next match).
    pub(in crate::ui::view) scroll_glide: Option<ScrollGlide>,
    pub(in crate::ui::view) menu: Option<Menu>,
    /// Search in the output: the bar and the matches the element draws.
    pub(crate) search: crate::ui::search::SearchState,
    /// ⌘-links: the link under the mouse while ⌘ is held is underlined by the element.
    pub(crate) links: crate::ui::links::LinkState,
    pub(in crate::ui::view) started: Instant,
    pub(in crate::ui::view) process_refresh: Option<Task<()>>,
    pub(in crate::ui::view) _events: Task<()>,
    pub(in crate::ui::view) _subscriptions: Vec<Subscription>,
}
