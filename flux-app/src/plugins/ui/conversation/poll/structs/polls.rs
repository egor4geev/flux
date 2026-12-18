use std::collections::{BTreeSet, HashMap, HashSet};

/// What the user does with the polls of a conversation before the plugin hears of it.
#[derive(Debug, Default)]
pub(in crate::plugins::ui::conversation) struct Polls {
    /// The options checked in a poll of several choices, by (message, part), until Vote.
    pub(in crate::plugins::ui::conversation::poll) checked: HashMap<(String, usize), BTreeSet<u32>>,
    /// The quizzes whose explanation is open, by (message, part).
    pub(in crate::plugins::ui::conversation::poll) explained: HashSet<(String, usize)>,
}
