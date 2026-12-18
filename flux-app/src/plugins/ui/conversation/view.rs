//! A plugin's conversation (API 0.5, FluxGram part 1): the `conversation` element of a tool
//! window — a message feed with a field, as a chat. Its messages come as changes by id
//! (`ui.update-conversation`): put (add or replace, kept sorted by `order`), remove, the state of
//! the history above and below, the "New messages" line, a reveal, the field's quote and text.
//! A new view of the window keeps them (by the element's id): [`Conversation`] is an entity of its
//! own, [`crate::plugins::view::PluginView`] holds one per element and passes its events on.
//!
//! The feed is a gpui `list` of messages of any height, aligned to the bottom: only what is on
//! screen (and a screen around it) is laid out and drawn. Each change is spliced into the list by
//! the message's place, so a page of history put above leaves what the user sees where it is, and
//! a message put below the last one keeps the feed at the bottom if it was there. Scrolling within
//! about a screen of an end asks for more (`load-older`, `load-newer`, once per state of the
//! history); the messages on screen go to the plugin as `visible(first, last)`, at most every
//! [`VISIBLE_EVERY`] while scrolling and once more when it settles — only while the user can see
//! them: the conversation in sight (its window shown, its tab the active one) in the active window.
//! They go again when the window becomes active or the conversation comes into sight, and when a
//! put changes what is on screen (a new message at the bottom): the plugin marks them read.
//!
//! A message: incoming on the left (in a group the author's colored name on the first of a run,
//! the avatar beside the last), outgoing on the right in the accent bubble; the time, "edited" and
//! the delivery marks at the bubble's foot; a reply's quote, "Forwarded from"; styled text with
//! links and spoilers, code blocks highlighted as the language's files are, quotes, pictures (an
//! album as a grid), stickers without a bubble, files, link previews, placeholders, notices in the
//! middle; reactions under it. Its menu holds the plugin's actions (also on a bar over the hovered
//! message) and Flux's own: Copy Text; Open, Show in Finder (Explorer), Save As… for a downloaded
//! picture or file. The field: ↵ sends, ⇧↵ starts a line; the quote being answered with ×; files
//! by the paperclip, by dropping, by pasting (a pasted picture is saved to a file first), a picture
//! file's chip with its thumbnail; a file handed to the conversation is a picture the plugin may
//! show (`plugins::images::grant`). Editing a message (`editing`): a bar over the field with the
//! original text, the field takes the text; ↵ sends `edited`, Esc or × `edit-cancelled`; ↑ in the
//! empty field asks for the last message to edit (`edit-last`). A quote or an edit the plugin puts
//! over the field gives it the keyboard, when the window is the active one.
//!
//! Part 4 (API 0.5): voice messages, videos and animated stickers are [`media`]'s — players by
//! `flux-media`, frames asked for only while something plays on screen; the field's panel of
//! emoji, stickers and GIFs is [`panel`]'s. Part 5: the bar of the chat's pinned message over the
//! feed is [`pinned`]'s; the field shows its Markdown as it is typed ([`markup`]); its
//! suggestions — members for "@", bots' commands for "/" — are [`suggest`]'s; a right click on
//! Send lists the field's other ways to send (`send-options`, as `composed-with`) in a menu above
//! it; a plugin's picker under "<conversation>/field" opens above the field. A channel's
//! post shows its views at the foot, a forum's message its topic over the text, an advertisement
//! its label in place of the time; the buttons under a message, the button in place of the field
//! ("Join", "Mute") and a bot's keyboard over the field (its ⌨ in the field) are [`keyboard`]'s.
//! Selecting messages — "Select" in a message's menu, the circles, the bar in place of the field
//! with the plugin's `selection-actions` and Copy — is [`selecting`]'s; the messages to forward
//! (`forwarding`) have their bar over the field, like a quote, and ↵ sends them with no text.
//! A poll — voting, its results, a quiz's explanation — is [`poll`]'s; the reactions the user may
//! put (a ☺ on the hover bar opens their row, a chip under a message toggles its own) are
//! [`reactions`]'s.
//!
//! Nothing here asks for frames by itself: an idle conversation draws nothing.
//!
//! [`pinned`]: super::pinned
//! [`media`]: super::media
//! [`panel`]: super::panel
//! [`markup`]: crate::plugins::model::conversation::markup
//! [`suggest`]: super::suggest
//! [`keyboard`]: super::keyboard
//! [`selecting`]: super::selecting
//! [`poll`]: super::poll
//! [`reactions`]: super::reactions

/// The enums, one per file.
mod enums {
    pub(super) mod conversation_event;
    pub(super) mod mark;
}
/// The structs, one per file.
mod structs {
    pub(super) mod code;
    pub(super) mod conversation;
    pub(super) mod field_edit;
    pub(super) mod look;
    pub(super) mod menu;
    pub(super) mod sight;
    pub(super) mod transcript_overlay;
    pub(super) mod viewer;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod attachments;
    pub(super) mod bindings;
    pub(super) mod conversation;
    pub(super) mod file_access;
    pub(super) mod formatting;
    pub(super) mod layout;
    pub(super) mod links;
    mod mark;
    pub(super) mod measurement;
    pub(super) mod message_labels;
    pub(super) mod message_style;
    pub(super) mod pictures;
    pub(super) mod quotes;
    pub(super) mod selection;
    pub(super) mod time_and_size;
    mod transcript_overlay;
}

pub use enums::conversation_event::ConversationEvent;
use enums::mark::Mark;
pub(super) use implementations::attachments::message_text;
use implementations::attachments::{drag_listener, offers};
pub use implementations::bindings::init;
use implementations::bindings::{CONTEXT, FIELD_CONTEXT};
pub(crate) use implementations::bindings::{
    CancelEdit, ClearSelection, CopySelection, FormatBold, FormatItalic, FormatLink,
    FormatMonospace, FormatSpoiler, FormatStrikethrough, SelectAllMessages, Send, ShowFieldMenu,
};
use implementations::conversation::{BUBBLE_PADDING_X, FILE_ICON};
pub(super) use implementations::conversation::{
    COLUMN_PADDING, COLUMN_WIDTH, LINE_HEIGHT, PHOTO_HEIGHT, PHOTO_WIDTH, VISIBLE_EVERY,
};
pub(crate) use implementations::file_access::{blurred_preview, open_with_system, reveal_path};
use implementations::file_access::{dirs_downloads, save_pasted};
use implementations::formatting::{format_marks, link_marks};
use implementations::layout::{code_parts_changed, layout_same, same_run};
pub(super) use implementations::links::rich_runs;
use implementations::links::{is_web_link, shown_addresses};
pub(super) use implementations::measurement::TEXT_SIZE;
use implementations::measurement::natural_width;
use implementations::message_labels::{
    day_divider, loading_pill, render_meta, render_notice, short_count, unread_divider,
};
pub(super) use implementations::message_style::window_active;
use implementations::message_style::{is_picture, styling};
pub(super) use implementations::pictures::{PICTURE_RADIUS, fit};
pub use implementations::pictures::{render_avatar, render_picture};
use implementations::quotes::{field_bar, quote_block, quote_lines};
use implementations::selection::{quote, select_key, selectable_texts, stretch};
pub(super) use implementations::time_and_size::{civil_date, local_seconds};
use implementations::time_and_size::{file_size, unix_now};
use structs::code::Code;
pub use structs::conversation::Conversation;
use structs::field_edit::FieldEdit;
use structs::look::Look;
use structs::menu::Menu;
use structs::sight::Sight;
use structs::transcript_overlay::TranscriptOverlay;
use structs::viewer::Viewer;
