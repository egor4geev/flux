use gpui::Entity;

use crate::input::TextInput;
use crate::prompt_input::PromptInput;

/// What a typed value is typed in.
pub(in crate::ui::params) enum FieldInput {
    Line(Entity<TextInput>),
    Area(Entity<PromptInput>),
}
