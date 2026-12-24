use std::time::SystemTime;

use flux_agent::AgentDescriptor;

use crate::agents::{self, CliState};
use crate::base::region_guard::Verdict;
use crate::frame::ui::settings_view::{AgentFacts, AgentState};

impl AgentFacts {
    pub(in crate::frame::ui::settings_view) fn agent(&self) -> &AgentDescriptor {
        self.factory.descriptor()
    }

    pub(in crate::frame::ui::settings_view) fn id(&self) -> &str {
        self.agent().id.as_str()
    }

    /// Its program as the user would type it.
    pub(in crate::frame::ui::settings_view) fn program(&self) -> &str {
        let names = &self.agent().process_names;
        names.first().map_or(self.id(), String::as_str)
    }

    /// How it is, the most important first: nothing else matters while its program is missing.
    pub(in crate::frame::ui::settings_view) fn state(&self, now: SystemTime) -> AgentState {
        match &self.runtime.cli {
            CliState::Checking => return AgentState::Checking,
            CliState::Missing => return AgentState::Missing,
            CliState::NoGitBash => return AgentState::NeedsGit,
            CliState::SignedOut { .. } => return AgentState::SignedOut,
            CliState::Failed(error) => return AgentState::Down(error.clone()),
            CliState::Ready { .. } => {}
        }
        match &self.verdict {
            Verdict::Blocked(_) => return AgentState::Blocked,
            Verdict::Unknown(_) => return AgentState::Offline,
            Verdict::Off | Verdict::Checking | Verdict::Allowed(_) => {}
        }
        let spent = self.limits.as_ref();
        match spent.and_then(|limits| agents::spent_until(limits, now)) {
            Some(until) => AgentState::Spent(until),
            None => AgentState::Ready,
        }
    }

    pub(in crate::frame::ui::settings_view) fn account(&self) -> Option<&str> {
        match &self.runtime.cli {
            CliState::Ready { account, .. } => account.as_deref(),
            _ => None,
        }
    }

    pub(in crate::frame::ui::settings_view) fn version(&self) -> Option<&str> {
        match &self.runtime.cli {
            CliState::Ready { version, .. } => Some(version),
            CliState::SignedOut { version, .. } => version.as_deref(),
            _ => None,
        }
    }

    /// The program answered that the user is signed in.
    pub(in crate::frame::ui::settings_view) fn signed_in(&self) -> bool {
        matches!(self.runtime.cli, CliState::Ready { .. })
    }
}

#[cfg(test)]
pub(in crate::frame::ui::settings_view) mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use flux_agent::region::Location;
    use flux_agent::{AgentFactory, LimitStatus, LimitWindow, RateLimits};

    use super::*;
    use crate::agents::AgentRuntimeState;
    use crate::base::region_guard::{Check, Failure};
    use crate::base::settings::AgentConfig;

    /// The agents of Flux, as its registry has them.
    pub(in crate::frame::ui::settings_view) fn factories() -> [Arc<dyn AgentFactory>; 3] {
        [
            Arc::new(flux_claude::ClaudeFactory::new()),
            Arc::new(flux_codex::CodexFactory::new()),
            Arc::new(flux_acp::AcpFactory::gemini()),
        ]
    }

    pub(in crate::frame::ui::settings_view) fn facts(
        factory: Arc<dyn AgentFactory>,
        cli: CliState,
    ) -> AgentFacts {
        AgentFacts {
            factory,
            config: AgentConfig::default(),
            runtime: AgentRuntimeState {
                cli,
                ..AgentRuntimeState::default()
            },
            limits: None,
            asking_limits: false,
            verdict: Verdict::Off,
            asking_country: false,
            main: false,
            own_proxy: false,
            login: None,
            found: None,
        }
    }

    pub(in crate::frame::ui::settings_view) fn ready() -> CliState {
        CliState::Ready {
            executable: PathBuf::from("/usr/local/bin/agent"),
            version: "1.0".into(),
            account: Some("dev@prism.app".into()),
        }
    }

    fn check(country: &str) -> Check {
        Check {
            location: Location {
                country: country.into(),
                ip: None,
            },
            at: Instant::now(),
        }
    }

    #[test]
    fn the_program_comes_before_the_country_and_the_country_before_the_limit() {
        let now = SystemTime::now();
        let [claude, ..] = factories();
        let until = now + Duration::from_secs(600);
        let spent = RateLimits {
            status: LimitStatus::Rejected,
            five_hour: Some(LimitWindow {
                utilization: 1.,
                resets_at: until,
            }),
            seven_day: None,
            groups: Vec::new(),
        };
        let state = |cli, verdict| {
            let mut facts = facts(claude.clone(), cli);
            facts.verdict = verdict;
            facts.limits = Some(spent.clone());
            facts.state(now)
        };
        let blocked = || Verdict::Blocked(check("RU"));
        assert_eq!(state(CliState::Checking, blocked()), AgentState::Checking);
        assert_eq!(state(CliState::Missing, blocked()), AgentState::Missing);
        assert_eq!(state(CliState::NoGitBash, blocked()), AgentState::NeedsGit);
        assert_eq!(
            state(CliState::Failed("no".into()), blocked()),
            AgentState::Down("no".into())
        );
        let signed_out = CliState::SignedOut {
            executable: PathBuf::from("agent"),
            version: None,
        };
        assert_eq!(state(signed_out, blocked()), AgentState::SignedOut);
        assert_eq!(state(ready(), blocked()), AgentState::Blocked);
        let unknown = Verdict::Unknown(Failure {
            error: "timed out".into(),
            at: Instant::now(),
        });
        assert_eq!(state(ready(), unknown), AgentState::Offline);
        let allowed = Verdict::Allowed(check("FI"));
        assert_eq!(state(ready(), allowed.clone()), AgentState::Spent(until));
        let mut well = facts(claude.clone(), ready());
        well.verdict = allowed;
        assert_eq!(well.state(now), AgentState::Ready);
    }

    #[test]
    fn only_a_signed_in_agent_has_an_account() {
        let [_, chatgpt, _] = factories();
        let signed_in = facts(chatgpt.clone(), ready());
        assert_eq!(signed_in.account(), Some("dev@prism.app"));
        assert_eq!(signed_in.version(), Some("1.0"));
        assert_eq!(signed_in.program(), "codex");
        let missing = facts(chatgpt, CliState::Missing);
        assert!(!missing.signed_in());
        assert_eq!((missing.account(), missing.version()), (None, None));
    }
}
