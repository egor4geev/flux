//! The bar of a chat's pinned message (API 0.5, FluxGram part 5): `pinned` changes put it over
//! the feed — under the window's header, above the bar of what plays when both show. On its left
//! a line cut into as many pieces as there are pinned messages (at most [`PIECES`] in sight: the
//! rest scroll with the lit one; the newest is the lowest, as in the messengers), the message's
//! picture when it has one, the title in the accent over the message's line, the plugin's icon
//! buttons at the right end. A click on the bar comes as `pinned-clicked(message)` — the plugin
//! reveals the message and puts the next one; a click on a button as `pinned-action`.
//!
//! A new pinned message just takes the old one's place: the bar asks for no frames by itself.

/// Methods, trait implementations and free functions.
mod implementations {
    mod conversation;
    pub(super) mod indicator;
}

pub(super) use implementations::indicator::*;
