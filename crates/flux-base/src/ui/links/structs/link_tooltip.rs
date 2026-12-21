use crate::markdown::Block;

/// The tooltip of a link outside the editor (a commit message, the chat, Markdown): empty until the
/// plugin answers, then its Markdown in a popup; or a web link's address.
pub struct LinkTooltip {
    pub(in crate::ui::links) blocks: Option<Vec<Block>>,
}
