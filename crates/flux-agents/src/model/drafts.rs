//! The messages being written, kept while their chats are closed and across a restart: by the chat's
//! session, and those of new chats, which have no session yet. A new chat takes up the latest one
//! left by another ([`HeldDrafts`] — those that open chats hold).

/// The enums, one per file.
mod enums {
    pub(super) mod draft_key;
}
/// The structs, one per file.
mod structs {
    pub(super) mod draft;
    pub(super) mod draft_book;
    pub(super) mod held_drafts;
}
/// The code of the types.
mod implementations {
    mod draft_book;
    mod held_drafts;
}

pub(crate) use enums::draft_key::DraftKey;
pub(crate) use structs::draft::Draft;
pub(crate) use structs::draft_book::DraftBook;
pub(crate) use structs::held_drafts::HeldDrafts;
