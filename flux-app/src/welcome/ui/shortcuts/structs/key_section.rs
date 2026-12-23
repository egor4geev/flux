/// A section of the window of keys: its title and its commands — the action's name and what the
/// window calls it.
pub(in crate::welcome::ui::shortcuts) struct KeySection {
    pub(in crate::welcome::ui::shortcuts) title: &'static str,
    pub(in crate::welcome::ui::shortcuts) keys: &'static [(&'static str, &'static str)],
}
