use gpui::{Action, SharedString};

#[cfg(doc)]
use crate::search::command_usage;

pub(in crate::search::ui::command_palette) struct Command {
    /// What the palette's memory knows it by ([`command_usage`]): the action's name, or the
    /// plugin's command or tool window.
    pub(in crate::search::ui::command_palette) key: String,
    /// Full label, which fuzzy search matches against: "editor: move word left".
    pub(in crate::search::ui::command_palette) label: String,
    /// Namespace length in characters (up to ": "): match positions are split between the chip and
    /// the name.
    pub(in crate::search::ui::command_palette) namespace_chars: usize,
    /// English namespace («file tree»): it picks the color of the chip, whatever the language.
    pub(in crate::search::ui::command_palette) namespace: String,
    /// Key binding in the system's notation, if there is one.
    pub(in crate::search::ui::command_palette) keys: Option<SharedString>,
    pub(in crate::search::ui::command_palette) action: Box<dyn Action>,
    /// A plugin grayed the command out: it is shown dimmed and doesn't run.
    pub(in crate::search::ui::command_palette) enabled: bool,
}
