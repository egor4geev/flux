//! Agent probes, their on-disk cache, session directories and background session listings.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_agent::{AgentFactory, AgentSettings, AgentStatus, RateLimits, SavedSession};

use crate::history;
use crate::model::store::{
    AgentRuntimeState, CachedAgent, CliState, ProbeCache, update_probe_cache,
};

/// Probes an agent factory on a background thread and returns its full [`AgentRuntimeState`].
pub fn probe_agent(factory: &dyn AgentFactory, settings: &AgentSettings) -> AgentRuntimeState {
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO_CLAUDE_MISSING").is_some()
        && factory.descriptor().id.as_str() == "claude"
    {
        return AgentRuntimeState {
            cli: CliState::Missing,
            ..AgentRuntimeState::default()
        };
    }
    // The pages of the agents show invented accounts: no real one is asked for.
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO_AGENTS").is_some() {
        return AgentRuntimeState::default();
    }
    let status = factory.probe(settings);

    use flux_base::telemetry::{EnvironmentUpdate, update_environment};
    let installed = !matches!(status, AgentStatus::Missing);
    let id = &factory.descriptor().id;
    update_environment(EnvironmentUpdate {
        has_claude_cli: (id.as_str() == "claude").then_some(installed),
        has_codex_cli: matches!(id.as_str(), "chatgpt" | "codex").then_some(installed),
        has_agy_cli: matches!(id.as_str(), "gemini" | "agy").then_some(installed),
        uses_proxy: matches!(settings.proxy, flux_agent::ProxyConfig::Custom(_)).then_some(true),
        ..Default::default()
    });
    let (tier, models, modes, efforts) = match &status {
        AgentStatus::Ready {
            tier,
            models,
            modes,
            efforts,
            ..
        } => (tier.clone(), models.clone(), modes.clone(), efforts.clone()),
        _ => (None, Vec::new(), Vec::new(), Vec::new()),
    };
    AgentRuntimeState {
        cli: CliState::from_status(status),
        tier,
        models,
        modes,
        efforts,
        commands: Vec::new(),
        default_model: None,
    }
}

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

pub(crate) fn load_probe_cache() -> ProbeCache {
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
pub(crate) fn save_probe_state(
    agent_id: &str,
    configured_path: Option<PathBuf>,
    state: &AgentRuntimeState,
) {
    let mut cache = load_probe_cache();
    if update_probe_cache(&mut cache, agent_id, configured_path, state) {
        write_probe_cache(&cache);
    }
}

pub(crate) fn save_cached_limits(agent_id: &str, limits: &RateLimits) {
    let mut cache = load_probe_cache();
    if let Some(entry) = cache.agents.get_mut(agent_id) {
        entry.limits = Some(limits.clone());
        write_probe_cache(&cache);
    }
}

/// Returns the cached runtime state for `agent_id` if its configured path matches and the binary
/// still exists on disk.
pub fn cached_agent_state(
    agent_id: &str,
    configured_path: Option<&Path>,
) -> Option<AgentRuntimeState> {
    let cache = load_probe_cache();
    let entry = cache.agents.get(agent_id)?;
    if stale_cache_entry(entry, configured_path) {
        return None;
    }
    Some(entry.to_runtime_state())
}

/// Checks the configured path and binary on the caller's thread during a cache lookup.
pub(crate) fn stale_cache_entry(entry: &CachedAgent, configured_path: Option<&Path>) -> bool {
    entry.configured_path.as_deref() != configured_path || !entry.executable.exists()
}

/// Resolves the session directory on the caller's thread when building start options.
pub(crate) fn session_cwd(root: Option<PathBuf>) -> PathBuf {
    root.or_else(flux_platform::paths::home)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Lists and sorts saved sessions across enabled agents on a background thread.
pub(crate) fn list_history(
    targets: Vec<(Arc<dyn AgentFactory>, AgentSettings)>,
    root: PathBuf,
) -> Vec<SavedSession> {
    let mut all = Vec::new();
    for (factory, agent_settings) in targets {
        if let Ok(mut list) = factory.list_sessions(&agent_settings, &root) {
            all.append(&mut list);
        }
    }
    history::apply_custom_titles(&mut all);
    all.sort_by_key(|a| std::cmp::Reverse(a.modified));
    all
}

/// Lists one agent's sessions with custom titles on a background thread for restoration.
pub(crate) fn list_for_restore(
    factory: Arc<dyn AgentFactory>,
    agent_settings: AgentSettings,
    roots: Vec<PathBuf>,
) -> Result<Vec<SavedSession>, flux_agent::AgentError> {
    let mut listed: Vec<SavedSession> = Vec::new();
    for (index, root) in roots.into_iter().enumerate() {
        if !root.is_dir() {
            continue;
        }
        if index == 0 {
            listed = factory.list_sessions(&agent_settings, &root)?;
        } else if let Ok(extra) = factory.list_sessions(&agent_settings, &root) {
            for session in extra {
                if !listed.iter().any(|known| known.id == session.id) {
                    listed.push(session);
                }
            }
        }
    }
    history::apply_custom_titles(&mut listed);
    Ok(listed)
}
