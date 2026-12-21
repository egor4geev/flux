use gpui::Subscription;

use flux_base::components as ui;
use flux_base::input::TextInput;

/// The page, made when Settings first show it.
pub struct EditorSettingsPage {
    /// The masks of the files that wrap, as typed: "*.md; *.txt".
    pub(in crate::ui::settings_page) masks: gpui::Entity<TextInput>,
    /// Where the extra indent's steps were drawn: the selected one's pill glides between them.
    pub(in crate::ui::settings_page) indent_steps: std::rc::Rc<ui::Segments>,
    pub(in crate::ui::settings_page) _subscription: Subscription,
}
