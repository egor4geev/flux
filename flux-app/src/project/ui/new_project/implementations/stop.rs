use crate::project::ui::new_project::Stop;

impl Stop {
    const ALL: [Stop; 7] = [
        Stop::Name,
        Stop::Identifier,
        Stop::Location,
        Stop::Preset,
        Stop::Task,
        Stop::Cancel,
        Stop::Create,
    ];

    /// The next stop that is there, around the end.
    pub fn step(self, forward: bool, there: impl Fn(Stop) -> bool) -> Stop {
        let count = Self::ALL.len();
        let at = Self::ALL.iter().position(|stop| *stop == self).unwrap_or(0);
        (1..=count)
            .map(|by| match forward {
                true => Self::ALL[(at + by) % count],
                false => Self::ALL[(at + count - by) % count],
            })
            .find(|stop| there(*stop))
            .unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_around_and_skips_what_isnt_there() {
        let there = |stop| stop != Stop::Identifier;
        assert_eq!(Stop::Name.step(true, there), Stop::Location);
        assert_eq!(Stop::Location.step(false, there), Stop::Name);
        assert_eq!(Stop::Name.step(false, there), Stop::Create);
        assert_eq!(Stop::Create.step(true, there), Stop::Name);
        assert_eq!(Stop::Name.step(true, |_| true), Stop::Identifier);
    }
}
