//! The field's suggestions (API 0.5, FluxGram part 5): a member for "@", a bot's command for "/".
//! A word at the caret that starts with one of the field's triggers (`composer-spec.triggers`:
//! "@" at a word's start, "/" only at the field's start) asks the plugin — `suggest(trigger,
//! text)` at once when the trigger is typed, then once per burst of typing; its answer
//! (`suggestions(text, items)`) is the list over the field, by the trigger, as Claude's field shows
//! its mentions. While the list has items, the field's ↑ ↓ ↵ ⇥ Esc drive it
//! ([`PromptInput::set_menu_open`]): ↵ or ⇥ (or a click) put the chosen item's `insert` in place
//! of the trigger and the word after it, Esc closes the list until the caret leaves the word. A
//! space, a line break or the caret leaving the word closes it too; an answer for another text
//! than the one at the caret now is dropped.
//!
//! [`PromptInput::set_menu_open`]: crate::base::prompt_input::PromptInput::set_menu_open

/// The structs, one per file.
mod structs {
    pub(super) mod suggest_state;
    pub(super) mod token;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod completion;
    mod conversation;
    mod suggest_state;
}

pub(super) use implementations::completion::token_at;
pub(super) use structs::suggest_state::Suggest;
pub(super) use structs::token::Token;
