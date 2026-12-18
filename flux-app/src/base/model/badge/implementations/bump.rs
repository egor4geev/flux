use std::time::Instant;

use crate::base::model::badge::Bump;
use crate::base::motion::{self, Curve};

impl Bump {
    /// Takes the count drawn now: when it grew since the last frame, a bump starts (animations
    /// on). Returns when the running bump started; it runs while [`motion::BOUNCE`] or `lasts` (a
    /// curve the caller drives from it as well, as the bell's wobble) does.
    pub fn track(&mut self, count: usize, lasts: Curve) -> Option<Instant> {
        let grew = self.seen.is_some_and(|seen| count > seen);
        self.since = match self.since {
            _ if grew && motion::enabled() => Some(Instant::now()),
            Some(since)
                if motion::running(since, motion::BOUNCE) || motion::running(since, lasts) =>
            {
                Some(since)
            }
            _ => None,
        };
        self.seen = Some(count);
        self.since
    }
}
