use std::path::PathBuf;

#[cfg(test)]
use flux_agent::RateLimits;

use crate::agents::model::store::{AgentRuntimeState, CachedAgent, CliState, ProbeCache};

/// A ready agent is remembered (its last limits kept); one found missing, signed out or failing is
/// forgotten — else the next start would show it ready from the cache, ask it for its limits and
/// tell plugins it is ready. A probe still running changes nothing. True when the cache changed.
pub(in crate::agents) fn update_probe_cache(
    cache: &mut ProbeCache,
    agent_id: &str,
    configured_path: Option<PathBuf>,
    state: &AgentRuntimeState,
) -> bool {
    match &state.cli {
        CliState::Checking => false,
        CliState::Ready {
            executable,
            version,
            account,
        } => {
            let limits = cache
                .agents
                .get(agent_id)
                .and_then(|entry| entry.limits.clone());
            cache.agents.insert(
                agent_id.to_string(),
                CachedAgent {
                    configured_path,
                    executable: executable.clone(),
                    version: version.clone(),
                    account: account.clone(),
                    tier: state.tier.clone(),
                    models: state.models.clone(),
                    modes: state.modes.clone(),
                    efforts: state.efforts.clone(),
                    commands: state.commands.clone(),
                    default_model: state.default_model.clone(),
                    limits,
                },
            );
            true
        }
        _ => cache.agents.remove(agent_id).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime(cli: CliState) -> AgentRuntimeState {
        AgentRuntimeState {
            cli,
            ..AgentRuntimeState::default()
        }
    }

    #[test]
    fn an_agent_no_longer_ready_leaves_the_probe_cache() {
        let ready = runtime(CliState::Ready {
            executable: PathBuf::from("/usr/local/bin/agy"),
            version: "1.0".into(),
            account: Some("me@example.com".into()),
        });
        let mut cache = ProbeCache::default();
        assert!(update_probe_cache(&mut cache, "gemini", None, &ready));
        if let Some(entry) = cache.agents.get_mut("gemini") {
            entry.limits = Some(RateLimits {
                status: flux_agent::LimitStatus::Allowed,
                five_hour: None,
                seven_day: None,
                groups: Vec::new(),
            });
        }
        // A new probe keeps the last limits.
        assert!(update_probe_cache(&mut cache, "gemini", None, &ready));
        assert!(cache.agents["gemini"].limits.is_some());
        // The agent's remembered default model round-trips through the probe cache.
        let mut with_default = ready.clone();
        with_default.default_model = Some("gemini-4-neon".into());
        assert!(update_probe_cache(
            &mut cache,
            "gemini",
            None,
            &with_default
        ));
        let json = serde_json::to_string(&cache).unwrap();
        let restored: ProbeCache = serde_json::from_str(&json).unwrap();
        assert_eq!(
            restored.agents["gemini"]
                .to_runtime_state()
                .default_model
                .as_deref(),
            Some("gemini-4-neon")
        );
        // Still checking: nothing changes.
        assert!(!update_probe_cache(
            &mut cache,
            "gemini",
            None,
            &runtime(CliState::Checking)
        ));
        assert!(cache.agents.contains_key("gemini"));
        let signed_out = runtime(CliState::SignedOut {
            executable: PathBuf::from("/usr/local/bin/agy"),
            version: None,
        });
        assert!(update_probe_cache(&mut cache, "gemini", None, &signed_out));
        assert!(!cache.agents.contains_key("gemini"));
        for gone in [
            CliState::Missing,
            CliState::Failed("no".into()),
            CliState::NoGitBash,
        ] {
            assert!(update_probe_cache(&mut cache, "gemini", None, &ready));
            assert!(update_probe_cache(
                &mut cache,
                "gemini",
                None,
                &runtime(gone)
            ));
            assert!(cache.agents.is_empty());
        }
        // Nothing cached: nothing to write.
        assert!(!update_probe_cache(
            &mut cache,
            "gemini",
            None,
            &runtime(CliState::Missing)
        ));
    }
}
