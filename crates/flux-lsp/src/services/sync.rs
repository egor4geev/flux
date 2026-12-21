//! Document synchronization: our edits → `textDocument/didChange` content changes, and what the
//! server wants synchronized.

/// The structs, one per file.
mod structs {
    pub(super) mod advance;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod advance;
    pub(super) mod capabilities;
    pub(super) mod changes;
    pub(super) mod text_length;
}

pub use implementations::capabilities::change_kind;
pub use implementations::capabilities::open_close;
pub use implementations::capabilities::save_include_text;
pub use implementations::changes::full_change;
pub use implementations::changes::incremental_changes;
use implementations::text_length::utf16_len;
use structs::advance::Advance;
