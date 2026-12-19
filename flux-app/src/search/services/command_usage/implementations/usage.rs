use crate::search::services::command_usage::Usage;

/// The rank halves in this many days without a choice.
pub const HALF_LIFE_DAYS: f64 = 7.;

const SECONDS_PER_DAY: f64 = 86_400.;

impl Usage {
    /// The frecency at `now` (seconds since the Unix epoch).
    pub fn frecency(&self, now: u64) -> f64 {
        let age_days = now.saturating_sub(self.last_used) as f64 / SECONDS_PER_DAY;
        self.rank * 0.5_f64.powf(age_days / HALF_LIFE_DAYS)
    }

    /// The usage after one more choice at `now`.
    pub(in crate::search::services::command_usage) fn chosen(self, now: u64) -> Self {
        Usage {
            count: self.count.saturating_add(1),
            last_used: now.max(self.last_used),
            rank: self.frecency(now) + 1.,
        }
    }
}
