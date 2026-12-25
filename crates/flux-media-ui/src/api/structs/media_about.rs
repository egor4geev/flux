use gpui::SharedString;

/// Who showed an item of the viewer, when, and what came with it: the line under it (a plugin's
/// chat).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaAbout {
    pub who: SharedString,
    pub when: SharedString,
    pub text: SharedString,
}
