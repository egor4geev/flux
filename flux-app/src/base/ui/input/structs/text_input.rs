use flux_core::Document;
use gpui::{FocusHandle, Pixels, SharedString};

use crate::base::icons::IconName;
use crate::base::ui::input::InputLayout;

pub struct TextInput {
    pub(in crate::base::ui::input) document: Document,
    pub(in crate::base::ui::input) focus_handle: FocusHandle,
    pub(in crate::base::ui::input) placeholder: SharedString,
    /// Text currently being typed through the IME (not yet committed).
    pub(in crate::base::ui::input) marked_range: Option<std::ops::Range<usize>>,
    /// Horizontal text offset: the cursor always stays within the field.
    pub(in crate::base::ui::input) scroll_x: Pixels,
    /// The previous frame's layout: the mouse and IME use it to convert pixels to positions.
    pub(in crate::base::ui::input) layout: Option<InputLayout>,
    pub(in crate::base::ui::input) selecting: bool,
    /// No inner padding: the height is a text line plus the border (a field inside a list row).
    pub(in crate::base::ui::input) compact: bool,
    /// The code font instead of the interface font: text search queries.
    pub(in crate::base::ui::input) code: bool,
    /// Icon to the left of the text (a magnifier on search fields).
    pub(in crate::base::ui::input) icon: Option<IconName>,
    /// No background or border: the field is embedded in a popover header; the border belongs to
    /// the window.
    pub(in crate::base::ui::input) borderless: bool,
    /// Large font size: the query in the header of the palette, file search, and go to line.
    pub(in crate::base::ui::input) large: bool,
    /// A password or a token (a plugin's secret setting): dots instead of the characters, and the
    /// text can't be copied or cut.
    pub(in crate::base::ui::input) masked: bool,
}
