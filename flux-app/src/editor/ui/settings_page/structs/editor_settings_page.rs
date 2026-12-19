use gpui::Subscription;

use crate::base::components as ui;
use crate::base::input::TextInput;

/// The page, made when Settings first show it.
pub struct EditorSettingsPage {
    /// The masks of the files that wrap, as typed: "*.md; *.txt".
    pub(in crate::editor::ui::settings_page) masks: gpui::Entity<TextInput>,
    /// Where the extra indent's steps were drawn: the selected one's pill glides between them.
    pub(in crate::editor::ui::settings_page) indent_steps: std::rc::Rc<ui::Segments>,
    pub(in crate::editor::ui::settings_page) _subscription: Subscription,
}
