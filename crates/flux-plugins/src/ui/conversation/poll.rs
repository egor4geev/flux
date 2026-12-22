//! A poll in a message (API 0.5, FluxGram part 5): the `poll` part — the question in bold, the
//! dim line of its kind ("Anonymous poll", "Quiz") under it, the options, the footer ("12
//! votes"). While it isn't answered each option is a row with a radio (a checkbox when several may
//! be chosen): a click on a row votes, or — several — checks it, and Vote by the footer sends the
//! checked ones; a vote comes as `poll-voted(message, part, options)` and the plugin puts the poll
//! again, answered. Answered (or closed), each row has its share on the left and a thin bar of it
//! under the text in the accent; the user's choice is marked ✓; a quiz's right answer is in the
//! success color, the user's wrong one in the error color; a quiz's explanation opens under the
//! options by the 💡 by the footer.
//!
//! What the user checked before Vote and the explanations opened are kept here by (message,
//! part); either changes the bubble's height, so the message is laid out again. Nothing asks for
//! frames.

/// The enums, one per file.
mod enums {
    pub(super) mod verdict;
}
/// The structs, one per file.
mod structs {
    pub(super) mod polls;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod conversation;
    mod polls;
    pub(super) mod results;
    mod verdict;
    pub(super) mod voting;
}

use enums::verdict::Verdict;
use implementations::results::{render_result, styled};
pub(super) use implementations::voting::WIDTH;
use implementations::voting::{click, verdict};
pub(super) use structs::polls::Polls;
