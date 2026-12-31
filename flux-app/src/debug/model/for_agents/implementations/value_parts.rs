use flux_dap::DebugCommand;

use crate::debug::model::for_agents::ValueParts;

/// Longer lists are read by so many parts at once.
const PAGE: usize = 100;

impl ValueParts {
    /// What the debugger is asked.
    pub(crate) fn command(&self) -> DebugCommand {
        DebugCommand::Variables {
            of: self.of,
            page: self.is_long().then_some((self.from, PAGE)),
        }
    }

    /// The parts after `read` of these; none — that was the last page.
    pub(crate) fn after(&self, read: usize) -> Option<Self> {
        let from = self.from + read;
        let more = self.is_long() && read > 0 && self.indexed.is_some_and(|all| from < all);
        more.then(|| Self {
            from,
            ..self.clone()
        })
    }

    /// The page with the part `name`, when parts go by their number.
    pub(crate) fn page_with(mut self, name: &str) -> Self {
        let number = name.trim_matches(['[', ']']).parse::<usize>().ok();
        if let Some(number) = number.filter(|number| self.indexed.is_some_and(|all| *number < all))
            && self.is_long()
        {
            self.from = number / PAGE * PAGE;
        }
        self
    }

    fn is_long(&self) -> bool {
        self.indexed.is_some_and(|all| all > PAGE)
    }
}
