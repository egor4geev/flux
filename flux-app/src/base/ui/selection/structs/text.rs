use gpui::{SharedString, TextLayout};

use crate::base::api::Joint;

/// One drawn text of a message: what it says, how it joins the one before, the list marker in
/// front of it, its layout once laid out this frame.
pub struct Text {
    pub text: SharedString,
    pub joint: Joint,
    pub marker: Option<SharedString>,
    pub(in crate::base::ui::selection) layout: Option<TextLayout>,
}
