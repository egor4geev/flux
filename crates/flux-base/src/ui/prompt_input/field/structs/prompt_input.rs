use std::rc::Rc;
use std::time::Instant;

use flux_core::Document;
use gpui::{FocusHandle, Pixels, SharedString};

use crate::model::prompt_input::field::{Stretches, Styling};
use crate::ui::prompt_input::field::PromptLayout;

pub struct PromptInput {
    pub(in crate::ui::prompt_input::field) document: Document,
    pub(in crate::ui::prompt_input::field) focus_handle: FocusHandle,
    pub(in crate::ui::prompt_input::field) placeholder: SharedString,
    /// Text currently being typed through the IME (not yet committed).
    pub(in crate::ui::prompt_input::field) marked_range: Option<std::ops::Range<usize>>,
    pub(in crate::ui::prompt_input::field) max_rows: usize,
    /// A page's text, not a message: larger letters, the field takes the height it is given.
    pub(in crate::ui::prompt_input::field) page: bool,
    /// The vertical scroll of a field taller than `max_rows`.
    pub(in crate::ui::prompt_input::field) scroll_y: Pixels,
    /// The caret moved or the text changed: the next frame scrolls the caret into view.
    pub(in crate::ui::prompt_input::field) autoscroll: bool,
    /// The x the caret keeps while ↑/↓ cross shorter rows.
    pub(in crate::ui::prompt_input::field) goal_x: Option<Pixels>,
    /// The previous frame's layout: the mouse and the IME convert pixels to positions with it.
    pub(in crate::ui::prompt_input::field) layout: Option<PromptLayout>,
    pub(in crate::ui::prompt_input::field) selecting: bool,
    /// The parent shows a list for the text at the caret: ↑ ↓ ↵ ⇥ Esc drive it.
    pub(in crate::ui::prompt_input::field) menu_open: bool,
    /// A change made for the user — the message sent, one from the history, a paste — glides the
    /// field's height to its new number of rows ([`motion::SMOOTH`](crate::motion::SMOOTH)): the height it starts from,
    /// and since when. Typing changes the height at once.
    pub(in crate::ui::prompt_input::field) height_glide: Option<(Pixels, Instant)>,
    /// The height drawn last: where a glide starts from.
    pub(in crate::ui::prompt_input::field) drawn_height: Pixels,
    /// Files on the clipboard go to the parent ([`PromptInputEvent::FilesPasted`](crate::api::PromptInputEvent::FilesPasted)), not their names
    /// as text.
    pub(in crate::ui::prompt_input::field) takes_files: bool,
    /// The parent's styling of the text, and its stretches for the text drawn last.
    pub(in crate::ui::prompt_input::field) styling: Option<Styling>,
    pub(in crate::ui::prompt_input::field) styled: Option<Rc<Stretches>>,
}
