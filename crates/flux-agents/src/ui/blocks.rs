//! The pieces the conversation's cards are made of (release 0.10.0), one look for the chat and the
//! console: the timeline of the agent's steps, the head of a question with its answer buttons and
//! the strip of several answers, a quiet line about what happened.
#![allow(
    dead_code,
    unused_imports,
    reason = "the parts of beta 2 (2B–2F) move the cards here one by one"
)]

/// Enums, one per file.
mod enums {
    pub(super) mod answer_look;
}
/// Structs, one per file.
mod structs {
    pub(super) mod step;
}
/// Free functions by purpose.
mod implementations {
    pub(super) mod answers;
    pub(super) mod notes;
    pub(super) mod steps;
}

pub(crate) use enums::answer_look::AnswerLook;
pub(crate) use implementations::answers::{answer_button, answer_row, answer_strip, ask_head};
pub(crate) use implementations::notes::{code_line, note};
pub(crate) use implementations::steps::{step, steps};
pub(crate) use structs::step::Step;
