use flux_core::Document;
use gpui::{FocusHandle, Pixels, SharedString};

use crate::icons::IconName;
use crate::ui::input::InputLayout;

pub struct TextInput {
    pub(in crate::ui::input) document: Document,
    pub(in crate::ui::input) focus_handle: FocusHandle,
    pub(in crate::ui::input) placeholder: SharedString,
    /// Text currently being typed through the IME (not yet committed).
    pub(in crate::ui::input) marked_range: Option<std::ops::Range<usize>>,
    /// Horizontal text offset: the cursor always stays within the field.
    pub(in crate::ui::input) scroll_x: Pixels,
    /// The previous frame's layout: the mouse and IME use it to convert pixels to positions.
    pub(in crate::ui::input) layout: Option<InputLayout>,
    pub(in crate::ui::input) selecting: bool,
    /// No inner padding: the height is a text line plus the border (a field inside a list row).
    pub(in crate::ui::input) compact: bool,
    /// The code font instead of the interface font: text search queries.
    pub(in crate::ui::input) code: bool,
    /// Icon to the left of the text (a magnifier on search fields).
    pub(in crate::ui::input) icon: Option<IconName>,
    /// No background or border: the field is embedded in a popover header; the border belongs to
    /// the window.
    pub(in crate::ui::input) borderless: bool,
    /// Large font size: the query in the header of the palette, file search, and go to line.
    pub(in crate::ui::input) large: bool,
    /// A page's title to edit: semibold letters larger than the rest of the page, no frame.
    pub(in crate::ui::input) title: bool,
    /// The field of a dialog, taller than the one of a bar.
    pub(in crate::ui::input) tall: bool,
    /// A password or a token (a plugin's secret setting): dots instead of the characters, and the
    /// text can't be copied or cut.
    pub(in crate::ui::input) masked: bool,
    /// What is typed is on its way somewhere: the text stays as it is, dimmed, with the focus.
    pub(in crate::ui::input) locked: bool,
}
