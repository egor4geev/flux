//! The prompt's text field: the field itself, which wraps and grows with its text ([`field`]), and
//! the marks of its styling it hides ([`conceal`]).

mod conceal;
mod field;

pub use conceal::Span;
pub use field::{
    Copy, Cut, Look, MenuAccept, MenuDismiss, MenuNext, MenuPrevious, Paste, PromptInput,
    SelectAll, Styling, init,
};

pub(crate) use crate::base::api::{Markup, PromptInputEvent};
