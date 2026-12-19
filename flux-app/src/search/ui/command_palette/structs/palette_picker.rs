use std::collections::HashMap;

use gpui::FocusHandle;

use crate::search::ui::command_palette::{Command, Row};

pub struct CommandPalette {
    /// Alphabetical by label.
    pub(in crate::search::ui::command_palette) commands: Vec<Command>,
    pub(in crate::search::ui::command_palette) rows: Vec<Row>,
    /// How much each command is used, by key, as of the palette's opening.
    pub(in crate::search::ui::command_palette) usage: HashMap<String, f64>,
    /// If the query is empty, the footer shows the total number of commands; otherwise "N of M".
    pub(in crate::search::ui::command_palette) query_empty: bool,
    /// Where focus was before opening: focus returns there, and the action is dispatched there.
    pub(in crate::search::ui::command_palette) previous_focus: Option<FocusHandle>,
}
