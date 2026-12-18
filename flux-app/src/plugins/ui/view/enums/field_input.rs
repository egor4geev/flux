use gpui::Entity;

use crate::base::input::TextInput;
use crate::base::prompt_input::PromptInput;

/// A field's input: a line, or several lines (API 0.3).
pub(in crate::plugins::ui::view) enum FieldInput {
    Line(Entity<TextInput>),
    Lines(Entity<PromptInput>),
}
