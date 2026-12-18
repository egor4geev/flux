use std::cell::Cell;
use std::rc::Rc;

use flux_plugin::api::dialogs::ChoiceOption;
use gpui::{Bounds, Entity, FocusHandle, Pixels, SharedString};

use crate::base::input::TextInput;
use crate::base::prompt_input::PromptInput;
use crate::editor::Editor;

pub(in crate::plugins::ui::form) enum Input {
    Text(Entity<TextInput>),
    /// Several lines in the code font (`code`): Flux's editor.
    Multiline(Entity<Editor>),
    /// Several lines in the interface's font.
    Lines(Entity<PromptInput>),
    Choice {
        options: Vec<ChoiceOption>,
        selected: usize,
        focus: FocusHandle,
        /// Where the dropdown was drawn: its menu opens under it.
        bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    },
    Toggle {
        on: bool,
        focus: FocusHandle,
    },
    Note(SharedString),
}
