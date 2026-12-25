use gpui::Action;

/// A group of keys: its title, its commands (the action, as the palette
/// names it).
pub(in crate::welcome::ui::shortcuts) struct Group {
    pub(in crate::welcome::ui::shortcuts) title: &'static str,
    pub(in crate::welcome::ui::shortcuts) keys: Vec<(Box<dyn Action>, &'static str)>,
}
