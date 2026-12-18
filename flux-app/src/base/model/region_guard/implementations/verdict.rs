use std::time::Instant;

use flux_agent::region::Location;

use crate::base::model::region_guard::{Refusal, Verdict};

impl Verdict {
    /// The agent may go.
    pub fn allows(&self) -> bool {
        matches!(self, Verdict::Off | Verdict::Allowed(_))
    }

    /// The agent is blocked (the country is on its list or unknown).
    pub fn blocks(&self) -> bool {
        matches!(self, Verdict::Blocked(_) | Verdict::Unknown(_))
    }

    /// Where the network saw this route at the last answer.
    pub fn location(&self) -> Option<&Location> {
        match self {
            Verdict::Allowed(check) | Verdict::Blocked(check) => Some(&check.location),
            _ => None,
        }
    }

    /// When the last answer came.
    pub fn checked_at(&self) -> Option<Instant> {
        match self {
            Verdict::Allowed(check) | Verdict::Blocked(check) => Some(check.at),
            Verdict::Unknown(failure) => Some(failure.at),
            Verdict::Off | Verdict::Checking => None,
        }
    }

    /// Why the agent doesn't go, when it is blocked.
    pub fn refusal(&self) -> Option<Refusal> {
        match self {
            Verdict::Blocked(check) => Some(Refusal {
                country: Some(check.location.country.clone()),
            }),
            Verdict::Unknown(_) => Some(Refusal { country: None }),
            _ => None,
        }
    }

    /// What shows of the verdict: its kind and the country (an answer that only refreshes the time
    /// redraws nothing).
    pub(in crate::base::model::region_guard) fn sight(
        &self,
    ) -> (std::mem::Discriminant<Verdict>, Option<Location>) {
        (std::mem::discriminant(self), self.location().cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::region_guard::{Check, Failure};

    #[test]
    fn verdicts_block_and_allow() {
        let check = Check {
            location: Location {
                country: "RU".into(),
                ip: None,
            },
            at: Instant::now(),
        };
        assert!(Verdict::Off.allows());
        assert!(!Verdict::Checking.allows() && !Verdict::Checking.blocks());
        assert!(Verdict::Allowed(check.clone()).allows());
        assert_eq!(
            Verdict::Blocked(check).refusal(),
            Some(Refusal {
                country: Some("RU".into())
            })
        );
        let failure = Verdict::Unknown(Failure {
            error: "offline".into(),
            at: Instant::now(),
        });
        assert!(failure.blocks());
        assert_eq!(failure.refusal(), Some(Refusal { country: None }));
    }
}
