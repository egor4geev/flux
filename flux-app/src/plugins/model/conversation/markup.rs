//! The field's Markdown as it is typed (API 0.5, part 5): the looks of what the field's formatting
//! writes — `**bold**`, `__italic__`, `~~strikethrough~~`, `||spoiler||`, `` `code` ``,
//! ```` ``` ```` blocks, `[text](address)` — for [`PromptInput::set_styling`]. The rules are
//! those of the Markdown the plugin parses the sent text with (FluxGram: TDLib's `parseMarkdown`,
//! and the fake world's copy of it), so what the user sees while typing is what is sent: code
//! first — a run of one or three backticks to the next run of as many, a block's language on its
//! first line, nothing inside is markup; then the links (`[text](address)`, the text on one line,
//! the address without spaces) and the double marks, each from a mark to the next same mark. A
//! mark without its pair is plain text, shown as typed. The marks of a span are hidden — the
//! field shows the formatted text alone, as the messengers' fields do: typing the second `**`
//! turns the word bold and the asterisks vanish. A block's fences hide with its language; their
//! lines stay, empty, above and below the block's code (where the caret types before or after
//! the block).
//!
//! [`PromptInput::set_styling`]: crate::base::prompt_input::PromptInput::set_styling

/// The enums, one per file.
mod enums {
    pub(super) mod kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod parsed;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod kind;
    pub(super) mod parsing;
}

pub use enums::kind::Kind;
pub use implementations::parsing::{markup, parse, shown};
pub use structs::parsed::Parsed;
