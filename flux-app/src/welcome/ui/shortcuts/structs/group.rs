use gpui::Action;

/// A group of keys: its title, the width of its column, its commands (the action, as the palette
/// names it).
pub(in crate::welcome::ui::shortcuts) struct Group {
    pub(in crate::welcome::ui::shortcuts) title: &'static str,
    pub(in crate::welcome::ui::shortcuts) width: f32,
    pub(in crate::welcome::ui::shortcuts) keys: Vec<(Box<dyn Action>, &'static str)>,
}
