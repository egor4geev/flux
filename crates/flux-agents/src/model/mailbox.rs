//! Inter-agent mailbox queues, loop protection, turn-initiator routing, and reply extraction.
//!
//! Pure domain model with no GPUI dependency so every queue transition, reactive wakeup rule,
//! exchange limit, pause/resume path, and reply extraction edge case is tested without a window.

/// Enums, one per file.
mod enums {
    pub(super) mod enqueue_outcome;
    pub(super) mod envelope_kind;
    pub(super) mod mailbox_action;
    pub(super) mod pause_reason;
    pub(super) mod target_availability;
    pub(super) mod turn_initiator;
}
/// Structs, one per file.
mod structs {
    pub(super) mod envelope;
    pub(super) mod mailbox_book;
    pub(super) mod mailbox_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod already_read;
    pub(super) mod formatting;
    mod mailbox_book;
    mod mailbox_state;
    mod receipts;
}

pub use enums::enqueue_outcome::EnqueueOutcome;
pub use enums::envelope_kind::EnvelopeKind;
pub use enums::mailbox_action::MailboxAction;
pub use enums::pause_reason::PauseReason;
pub use enums::target_availability::TargetAvailability;
pub use enums::turn_initiator::TurnInitiator;
pub(crate) use implementations::already_read::already_read;
pub use implementations::formatting::{
    extract_turn_reply, format_envelope_prompt, should_reply_to_parent,
};
pub(crate) use implementations::formatting::{
    messages, plain_answer, turn_was_interrupted, user_turn_follows,
};
pub use structs::envelope::Envelope;
pub use structs::mailbox_book::MailboxBook;
pub use structs::mailbox_state::MailboxState;
