use crate::base::markdown::Block;

/// The tooltip of a link outside the editor (a commit message, the chat, Markdown): empty until the
/// plugin answers, then its Markdown in a popup; or a web link's address.
pub(crate) struct LinkTooltip {
    pub(in crate::base::model::links) blocks: Option<Vec<Block>>,
}
