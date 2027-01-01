use std::collections::HashSet;

use gpui::{Entity, Subscription, UniformListScrollHandle};

use crate::base::input::TextInput;
use crate::debug::model::asked::Asked;
use crate::debug::model::console_text::Written;
use crate::terminal::TerminalView;

/// The console: what was printed, the question to the program, the last answer opened.
pub(in crate::debug::ui::panel) struct ConsolePane {
    /// Made when the console is first looked at.
    pub(in crate::debug::ui::panel) screen: Option<(Entity<TerminalView>, Subscription)>,
    pub(in crate::debug::ui::panel) written: Written,
    /// The session the screen is about.
    pub(in crate::debug::ui::panel) session: Option<u64>,
    /// The reason of a failure is under the output.
    pub(in crate::debug::ui::panel) explained: bool,
    pub(in crate::debug::ui::panel) question: Entity<TextInput>,
    pub(in crate::debug::ui::panel) asked: Asked,
    /// The lines the user has asked in this session: what else was asked is the agent's.
    pub(in crate::debug::ui::panel) mine: HashSet<u64>,
    /// The answer whose parts were closed by the user.
    pub(in crate::debug::ui::panel) closed: Option<u64>,
    pub(in crate::debug::ui::panel) parts_scroll: UniformListScrollHandle,
}
