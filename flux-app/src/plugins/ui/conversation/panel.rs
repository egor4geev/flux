//! The field's panel (API 0.5, FluxGram part 4): a ☺ button by the field opens a panel over the
//! feed, by the field's right edge, with the tabs the composer names (`composer-spec.panel`):
//!
//! - Emoji — Flux's own ([`crate::plugins::emoji`]): the recent ones first, then by category; a search by
//!   the Russian and English names and keywords; a skin tone for all (six circles by the search,
//!   kept with the recent ones in their own file, [`crate::plugins::emoji::Recent`]). A click puts one into
//!   the field at the caret and gives the field the keyboard; the recent ones change the next time
//!   the panel opens, so nothing moves under the pointer.
//! - Stickers and GIFs — the plugin's: opening a tab (each time) comes as `panel-opened`, its
//!   content as `panel` changes ([`Panel::set_content`]; an answer to another search than the
//!   tab's current one is dropped) and `panel-put` ([`Panel::put`]); a spinner until the first
//!   comes. Stickers fit into squares, GIFs keep their proportions in rows of one height (each row
//!   filled edge to edge). The search goes out as `panel-searched` when the typing stops
//!   ([`SEARCH_DELAY`]); the items on screen as `panel-visible` (at most every
//!   [`VISIBLE_EVERY`]); near the end, while the tab's `more` is `more`, `panel-load-more`
//!   (once per state). A click sends one (`panel-chosen`), and the panel stays open. Animated
//!   stickers and GIFs play as in the feed, only those on screen, within the same limits
//!   ([`super::media::Media::render_animation`], [`super::media::Media::render_gif`]).
//!
//! Each tab's content is a `list` of rows (a section's heading, a row of items): only the rows on
//! screen are built. A strip of the sections at the bottom (the emoji's categories, the sticker
//! sets' pictures) scrolls to one and marks the one in sight.
//!
//! Esc, a click outside it or ☺ again closes it; the field keeps the keyboard (Esc in the panel's
//! search gives it back). Nothing here asks for frames by itself.
//!
//! [`SEARCH_DELAY`]: crate::plugins::ui::conversation::panel::implementations::conversation::SEARCH_DELAY
//! [`VISIBLE_EVERY`]: super::view::VISIBLE_EVERY

/// The structs, one per file.
mod structs {
    pub(super) mod panel_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod conversation;
    pub(super) mod escape;
    mod panel_state;
}
pub(super) use implementations::escape::field_escape;
pub(super) use structs::panel_state::Panel;
