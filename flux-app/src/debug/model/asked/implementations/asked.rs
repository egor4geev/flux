use crate::debug::model::asked::Asked;

const KEPT: usize = 100;

impl Asked {
    /// It has been asked; the same twice in a row is kept once.
    pub(crate) fn ask(&mut self, expression: &str) {
        if self.all.last().is_none_or(|last| last != expression) {
            self.all.push(expression.to_string());
            let old = self.all.len().saturating_sub(KEPT);
            self.all.drain(..old);
        }
        self.at = None;
        self.own.clear();
    }

    /// ↑: the one before; `now` — what is in the field. Nothing — there are none earlier.
    pub(crate) fn earlier(&mut self, now: &str) -> Option<&str> {
        let at = match self.at {
            Some(at) => at.checked_sub(1)?,
            None => {
                let last = self.all.len().checked_sub(1)?;
                self.own = now.to_string();
                last
            }
        };
        self.at = Some(at);
        Some(&self.all[at])
    }

    /// ↓: the one after, at the end what was in the field at first. Nothing — it is there already.
    pub(crate) fn later(&mut self) -> Option<&str> {
        let next = self.at? + 1;
        self.at = (next < self.all.len()).then_some(next);
        Some(self.at.map_or(&self.own, |at| &self.all[at]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_asked_comes_back_and_so_does_the_draft() {
        let mut asked = Asked::default();
        assert_eq!(asked.earlier("dr"), None);
        assert_eq!(asked.later(), None);
        for expression in ["one", "two", "two"] {
            asked.ask(expression);
        }
        assert_eq!(asked.earlier("dr"), Some("two"));
        assert_eq!(asked.earlier("two"), Some("one"));
        assert_eq!(asked.earlier("one"), None);
        assert_eq!(asked.later(), Some("two"));
        assert_eq!(asked.later(), Some("dr"));
        assert_eq!(asked.later(), None);
        // Asked from the middle, it is the last one.
        asked.earlier("");
        asked.earlier("");
        asked.ask("one");
        assert_eq!(asked.earlier(""), Some("one"));
        assert_eq!(asked.earlier(""), Some("two"));
    }

    #[test]
    fn only_the_last_ones_are_kept() {
        let mut asked = Asked::default();
        for number in 0..KEPT + 5 {
            asked.ask(&number.to_string());
        }
        assert_eq!(asked.all.len(), KEPT);
        assert_eq!(asked.all[0], "5");
    }
}
