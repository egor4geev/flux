//! A terminal on screen: one shell session ([`flux_term::Terminal`]) with its keyboard, IME,
//! mouse, clipboard, and drawing ([`TerminalElement`]).
//!
//! The panes of a terminal tab are `TerminalView`s ([`crate::ui::group`]). The search bar and
//! the ⌘-links are separate modules that keep their state here: [`crate::ui::search`],
//! [`crate::ui::links`].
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
//! ended, as the Run tool window of JetBrains IDEs. What has ended can be started again in its pane.
//!
//! Another view may show a terminal instead of a tab ([`SpawnSpec::hosted`]), also one without a
//! program, for a text that comes from elsewhere ([`TerminalView::display`]).
//!
//! [`program_keys`]: crate::model::input::program_keys
//! [`TerminalElement`]: crate::ui::element::TerminalElement
//! [`copies_selection`]: crate::model::input::copies_selection
//! [`SpawnSpec`]: crate::api::SpawnSpec
//! [`SpawnSpec::hosted`]: crate::api::SpawnSpec::hosted

/// The structs, one per file.
mod structs {
    pub(super) mod menu;
    pub(super) mod scroll_glide;
    pub(super) mod terminal_view;
}
/// The code: the methods and trait impls of the types above (named as their files), the start of a program, the menu,
/// the line about a program's end, and a terminal shown by another view.
mod implementations {
    mod exit_note;
    mod hosting;
    mod menu_opening;
    mod scroll_glide;
    mod starting;
    mod terminal_view;
}

use structs::menu::Menu;
use structs::scroll_glide::ScrollGlide;
pub use structs::terminal_view::TerminalView;
