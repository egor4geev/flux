use gpui::{Pixels, WrappedLine};

/// A logical line shaped for the frame.
pub(in crate::base::ui::prompt_input::field) struct ShapedLine {
    pub(in crate::base::ui::prompt_input::field) wrapped: WrappedLine,
    /// Top of the line's first row in the content.
    pub(in crate::base::ui::prompt_input::field) top: Pixels,
}
