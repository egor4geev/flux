use crate::debug::ui::panel::{Pane, Panes};

impl Default for Panes {
    fn default() -> Self {
        Self {
            left: Pane::Stack,
            right: Pane::Values,
            single: Pane::Values,
            before: None,
        }
    }
}

impl Panes {
    /// The user has chosen a part: nothing takes them from it.
    pub(in crate::debug::ui::panel) fn choose(&mut self, pane: Pane) {
        self.before = None;
        self.show(pane);
    }

    /// The program has ended: what is left of it is what it has printed.
    pub(in crate::debug::ui::panel) fn ended(&mut self) {
        self.before.get_or_insert((self.right, self.single));
        self.show(Pane::Console);
    }

    /// Another one begins: what the panel turned by itself it turns back.
    pub(in crate::debug::ui::panel) fn started(&mut self) {
        if let Some((right, single)) = self.before.take() {
            (self.right, self.single) = (right, single);
        }
    }

    fn show(&mut self, pane: Pane) {
        self.single = pane;
        match pane {
            Pane::Stack | Pane::Breakpoints => self.left = pane,
            Pane::Values | Pane::Console => self.right = pane,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(panes: &Panes) -> (Pane, Pane, Pane) {
        (panes.left, panes.right, panes.single)
    }

    #[test]
    fn the_console_of_the_last_program_gives_way_to_the_next_one() {
        let mut panes = Panes::default();
        panes.ended();
        assert_eq!(shown(&panes), (Pane::Stack, Pane::Console, Pane::Console));
        panes.started();
        assert_eq!(panes, Panes::default());
        // The narrow panel goes back to its own part, and again after every program.
        panes.choose(Pane::Stack);
        for _ in 0..2 {
            panes.ended();
            panes.started();
            assert_eq!(shown(&panes), (Pane::Stack, Pane::Values, Pane::Stack));
        }
    }

    #[test]
    fn a_console_the_user_has_opened_stays() {
        // While the program went, and after it.
        let mut before = Panes::default();
        before.choose(Pane::Console);
        before.ended();
        let mut after = Panes::default();
        after.ended();
        after.choose(Pane::Console);
        for mut panes in [before, after] {
            panes.started();
            assert_eq!(shown(&panes), (Pane::Stack, Pane::Console, Pane::Console));
        }
    }

    #[test]
    fn nothing_moves_after_a_choice() {
        let mut panes = Panes::default();
        panes.ended();
        panes.choose(Pane::Breakpoints);
        let chosen = panes;
        panes.started();
        assert_eq!(panes, chosen);
        assert_eq!(panes.left, Pane::Breakpoints);
    }
}
