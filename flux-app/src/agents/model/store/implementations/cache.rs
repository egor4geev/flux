use std::path::{Path, PathBuf};

use flux_agent::RateLimits;

use crate::agents::model::store::{AgentRuntimeState, CachedAgent, CliState, ProbeCache};

fn probe_cache_path() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("FLUX_AGENT_CACHE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(custom));
    }
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return None;
    }
    let home = flux_platform::paths::home()?;
    Some(flux_platform::paths::support_dir_in(&home).join("agent-probe-cache.json"))
}

pub(in crate::agents::model::store) fn load_probe_cache() -> ProbeCache {
    let Some(path) = probe_cache_path() else {
        return ProbeCache::default();
    };
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_probe_cache(cache: &ProbeCache) {
    let Some(path) = probe_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cache) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

/// Keeps the probe cache in step with a finished probe of `agent_id`.
pub(in crate::agents::model::store) fn save_probe_state(
    agent_id: &str,
    configured_path: Option<PathBuf>,
    state: &AgentRuntimeState,
) {
    let mut cache = load_probe_cache();
    if update_probe_cache(&mut cache, agent_id, configured_path, state) {
        write_probe_cache(&cache);
    }
}

/// A ready agent is remembered (its last limits kept); one found missing, signed out or failing is
/// forgotten — else the next start would show it ready from the cache, ask it for its limits and
/// tell plugins it is ready. A probe still running changes nothing. True when the cache changed.
fn update_probe_cache(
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

pub(in crate::agents::model::store) fn save_cached_limits(agent_id: &str, limits: &RateLimits) {
    let mut cache = load_probe_cache();
    if let Some(entry) = cache.agents.get_mut(agent_id) {
        entry.limits = Some(limits.clone());
        write_probe_cache(&cache);
    }
}

/// Returns the cached runtime state for `agent_id` if its configured path matches and the binary
/// still exists on disk.
pub(crate) fn cached_agent_state(
    agent_id: &str,
    configured_path: Option<&Path>,
) -> Option<AgentRuntimeState> {
    let cache = load_probe_cache();
    let entry = cache.agents.get(agent_id)?;
    if entry.configured_path.as_deref() != configured_path || !entry.executable.exists() {
        return None;
    }
    Some(entry.to_runtime_state())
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
