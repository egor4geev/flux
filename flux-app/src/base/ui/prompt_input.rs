//! The prompt's text field: the field itself, which wraps and grows with its text ([`field`]), and
//! the marks of its styling it hides ([`conceal`](crate::base::model::prompt_input::conceal)).

mod field;

pub use field::{
    Copy, Cut, MenuAccept, MenuDismiss, MenuNext, MenuPrevious, Paste, PromptInput, SelectAll, init,
};
