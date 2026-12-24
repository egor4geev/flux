use crate::frame::ui::start_screen::Stop;

impl Stop {
    const ALL: [Stop; 8] = [
        Stop::Field,
        Stop::Project,
        Stop::Agent,
        Stop::Mode,
        Stop::Shelf,
        Stop::OpenProject,
        Stop::NewProject,
        Stop::List,
    ];

    /// The next stop of ⇥ (or the previous one, ⇧⇥) that is `there`, around the page.
    pub fn step(self, forward: bool, there: impl Fn(Stop) -> bool) -> Stop {
        let count = Self::ALL.len();
        let at = Self::ALL.iter().position(|stop| *stop == self).unwrap_or(0);
        (1..count)
            .map(|step| {
                let step = if forward { step } else { count - step };
                Self::ALL[(at + step) % count]
            })
            .find(|stop| there(*stop))
            .unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_around_the_page_past_what_is_not_there() {
        let mut stop = Stop::Field;
        for _ in 0..Stop::ALL.len() {
            stop = stop.step(true, |_| true);
        }
        assert_eq!(stop, Stop::Field);
        assert_eq!(Stop::Field.step(false, |_| true), Stop::List);
        // No agent: no mode to choose; an empty list.
        let there = |stop| !matches!(stop, Stop::Mode | Stop::List);
        assert_eq!(Stop::Agent.step(true, there), Stop::Shelf);
        assert_eq!(Stop::Field.step(false, there), Stop::NewProject);
        assert_eq!(Stop::Field.step(true, |_| false), Stop::Field);
    }
}
