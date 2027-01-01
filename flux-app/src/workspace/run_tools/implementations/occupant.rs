use gpui::EntityId;

use crate::i18n::trf;
use crate::workspace::run_tools::Occupant;

impl Occupant {
    /// The run or the debugging `name`, which `agent` or the user has started and the user may have
    /// `taken` over.
    pub(in crate::workspace::run_tools) fn new(
        number: u64,
        name: &str,
        agent: Option<EntityId>,
        taken: bool,
    ) -> Self {
        let words = match agent {
            _ if taken => trf("{0} (you have control)", &[&name]),
            Some(_) => trf("{0} (started by another agent)", &[&name]),
            None => trf("{0} (started by you)", &[&name]),
        };
        Self { number, words }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_is_told_whose_it_is() {
        let agent = Some(EntityId::from(7));
        let words = |agent, taken| Occupant::new(3, "server", agent, taken).words;
        assert_eq!(words(None, false), "server (started by you)");
        assert_eq!(words(agent, false), "server (started by another agent)");
        assert_eq!(words(agent, true), "server (you have control)");
    }
}
