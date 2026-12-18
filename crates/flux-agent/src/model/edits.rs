//! File edit proposals and revert helpers shared across agents.

/// The structs, one per file.
mod structs {
    pub(super) mod edit_proposal;
}
/// The code: the methods of the type above (named as its file) and the edit texts of tool inputs.
mod implementations {
    mod edit_proposal;
    pub(super) mod edit_texts;
}

use implementations::edit_texts::apply_edit;
pub use implementations::edit_texts::{
    is_edit_tool, proposal, proposed_text, reverted_text, updated_input,
};
pub use structs::edit_proposal::EditProposal;
