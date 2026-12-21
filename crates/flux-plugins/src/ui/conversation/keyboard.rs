//! The buttons under a message (API 0.5, part 5): a bot's keyboard, an advertisement's button —
//! rows of them right under the bubble and as wide as it, a row's buttons sharing its width
//! evenly, as the design system's quiet buttons (a border, the hover's tint). A mark in a
//! button's corner tells what it does: ↗ opens a page, ↪ puts a text into the field; none — the
//! plugin answers it. A press comes as `keyboard-pressed(message, button)`.
//!
//! The button in place of the field (`field-button`: "Join" a channel, "Mute" one) is drawn here
//! too: a full-width flat button where the field would be — or, where the user can't write, the
//! plugin's line there (`field-note`), dim and in the middle; and a bot's keyboard over the field
//! (`reply-keyboard`): its rows between the feed and the field, the same buttons a little taller,
//! a row's sharing its width, scrolling when it is taller than two fifths of the conversation. The
//! field's ⌨ button shows and hides it; a press comes as `keyboard-pressed("", button)`. It is
//! drawn only when the conversation is, and asks for no frames of its own.

/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod button_layout;
    mod conversation;
}

use implementations::button_layout::{BUTTON_HEIGHT, BUTTON_PADDING_X, GAP};
pub(super) use implementations::button_layout::{
    field_placeholder, height, needed_width, reply_keyboard_shows, row_widths,
};
