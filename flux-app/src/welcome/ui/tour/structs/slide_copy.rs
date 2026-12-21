use gpui::{Action, SharedString};

/// A slide's words: its title, what it says, the keys it lists (an action and what it does) and
/// what the task's success says (`{0}` — the task's keys).
pub(in crate::welcome::ui::tour) struct Copy {
    pub(in crate::welcome::ui::tour) title: &'static str,
    pub(in crate::welcome::ui::tour) lead: SharedString,
    pub(in crate::welcome::ui::tour) keys: Vec<(Box<dyn Action>, &'static str)>,
    pub(in crate::welcome::ui::tour) done: &'static str,
}
