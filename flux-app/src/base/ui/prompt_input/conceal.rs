//! The marks the field hides (part 5). The parent's markup may name the characters of its spans'
//! marks — a plugin conversation's `**`, `__`, `[` and `](address)` — and the field shows the
//! formatted text alone, as the messengers' fields do, while its document stays the Markdown the
//! parent sends. [`Concealed`] maps the document's positions to the *places* of the shown text: a
//! hidden mark takes no room, the motions work on the shown text and the caret never stops between
//! marks ([`Concealed::rest`]), deleting what is shown keeps every mark's pair
//! ([`Concealed::delete`]), and a copy carries the Markdown that keeps its formatting
//! ([`Concealed::markdown`]). Made again only when the text changes.

/// The structs, one per file.
mod structs {
    pub(super) mod concealed;
    pub(super) mod span;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod concealed;
}

pub(in crate::base::ui::prompt_input) use structs::concealed::Concealed;
pub use structs::span::Span;
