use gpui::Entity;

use crate::base::ui::prompt_input::field::PromptInput;

/// The field's text (or placeholder), selection and caret.
pub(in crate::base::ui::prompt_input::field) struct PromptElement {
    pub(in crate::base::ui::prompt_input::field) input: Entity<PromptInput>,
}
