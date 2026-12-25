//! Where the pages of the agents take their facts from: the window's agents, or, in a scenario, a file with
//! invented ones (`FLUX_SCENARIO_AGENTS`), so that no real account gets into a screenshot.

use gpui::{App, Context, Window};

use crate::agents;
use crate::base::agent_registry;
use crate::base::region_guard;
use crate::base::settings;
use crate::frame::ui::settings_view::{AgentFacts, SettingsView};

/// The order of the agents in Settings; those it doesn't name come after.
const ORDER: [&str; 3] = ["claude", "chatgpt", "gemini"];

/// The agents Flux knows in the order Settings show them.
pub(crate) fn in_order(cx: &App) -> Vec<std::sync::Arc<dyn flux_agent::AgentFactory>> {
    let mut factories = agent_registry::all_factories(cx);
    factories.sort_by_key(|factory| {
        let id = factory.descriptor().id.as_str();
        let at = ORDER.iter().position(|known| *known == id);
        at.unwrap_or(ORDER.len())
    });
    factories
}

impl SettingsView {
    /// What is known of every agent now.
    pub(super) fn all_agents(&self, cx: &App) -> Vec<AgentFacts> {
        let ids = in_order(cx);
        ids.iter()
            .filter_map(|factory| self.agent(factory.descriptor().id.as_str(), cx))
            .collect()
    }

    /// What is known of the agent `id` now; `None` — Flux knows no such agent.
    pub(super) fn agent(&self, id: &str, cx: &App) -> Option<AgentFacts> {
        let factory = agent_registry::factory(id, cx)?;
        let config = settings::agent_config(id, cx);
        let guard = region_guard::global(cx);
        let default = agent_registry::default_factory(cx);
        let facts = AgentFacts {
            main: config.enabled && default.descriptor().id == factory.descriptor().id,
            own_proxy: self.custom_proxy_for.as_deref() == Some(id),
            verdict: region_guard::verdict_for(id, cx),
            asking_country: guard.is_some_and(|guard| guard.read(cx).is_checking()),
            config,
            runtime: agents::AgentRuntimeState::default(),
            limits: None,
            asking_limits: false,
            login: factory
                .login_command(&agent_registry::agent_settings(id, cx))
                .map(|command| agents::format_terminal_command(&command)),
            found: None,
            factory,
        };
        #[cfg(feature = "scenario")]
        if let Some(agents) = stand_in::agents() {
            return Some(stand_in::invented(facts, &agents[id]));
        }
        let store = self.claude.read(cx);
        let runtime = store.agent_state(id).cloned().unwrap_or_default();
        Some(AgentFacts {
            found: runtime.cli.executable().map(Into::into),
            runtime,
            limits: agents::limits_for(id, cx).cloned(),
            asking_limits: store.is_refreshing_limits(id),
            ..facts
        })
    }

    /// Asks the agent's program again: is it there, who is signed in.
    pub(super) fn check_agent(&mut self, id: &str, cx: &mut Context<Self>) {
        if invented() {
            return;
        }
        self.claude
            .update(cx, |store, cx| store.check_agent(id, cx));
    }

    /// Types a command into the terminal and waits until the agent answers that the user is signed in.
    pub(super) fn type_for_agent(
        &mut self,
        id: &str,
        command: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !invented() {
            self.claude
                .update(cx, |store, cx| store.watch_sign_in_for(id, cx));
        }
        window.dispatch_action(Box::new(agents::TypeInTerminal(command)), cx);
    }
}

/// How the agent `id` is in the scenario's file; `None` — there is no such file.
#[cfg(feature = "scenario")]
pub(crate) fn invented_state(id: &str) -> Option<agents::AgentRuntimeState> {
    stand_in::agents().map(|agents| stand_in::runtime(&agents[id]))
}

/// The agents shown are a scenario's: the real ones are left alone.
fn invented() -> bool {
    #[cfg(feature = "scenario")]
    return stand_in::agents().is_some();
    #[cfg(not(feature = "scenario"))]
    false
}

/// The agents of a scenario: `{"chatgpt": {"cli": "ready", "version": "0.142.0", "account": "dev@prism.app",
/// "tier": "Plus", "path": "/opt/homebrew/bin/codex", "models": [["gpt-6", "GPT-6"]], "five_hour": [24, 134],
/// "seven_day": [36, 5000]}}`. A limit is its percent and the minutes until it resets. `cli` — `ready`,
/// `signed_out`, `missing`, `no_git`, `down` with `error`; an agent that isn't in the file is being checked.
#[cfg(feature = "scenario")]
mod stand_in {
    use std::path::PathBuf;
    use std::sync::LazyLock;
    use std::time::{Duration, SystemTime};

    use flux_agent::{LimitStatus, LimitWindow, ModelOption, RateLimits};
    use serde_json::Value;

    use crate::agents::{AgentRuntimeState, CliState};
    use crate::frame::ui::settings_view::AgentFacts;

    /// A file that can't be read is no reason to show the real agents: then nothing is known of any.
    static AGENTS: LazyLock<Option<Value>> = LazyLock::new(|| {
        let path = std::env::var_os("FLUX_SCENARIO_AGENTS")?;
        let text = std::fs::read_to_string(path).unwrap_or_default();
        Some(serde_json::from_str(&text).unwrap_or_default())
    });

    pub(super) fn agents() -> Option<&'static Value> {
        AGENTS.as_ref()
    }

    fn text(from: &Value, key: &str) -> Option<String> {
        from[key].as_str().map(str::to_string)
    }

    fn limit(from: &Value) -> Option<LimitWindow> {
        let left = Duration::from_secs(from[1].as_u64()? * 60);
        Some(LimitWindow {
            utilization: from[0].as_f64()? as f32 / 100.,
            resets_at: SystemTime::now() + left,
        })
    }

    fn model(from: &Value) -> Option<ModelOption> {
        Some(ModelOption {
            id: from[0].as_str()?.to_string(),
            display_name: from[1].as_str()?.to_string(),
            description: String::new(),
            resolved: None,
            efforts: Vec::new(),
            disabled: false,
            supports_auto_mode: false,
        })
    }

    fn executable(from: &Value) -> PathBuf {
        PathBuf::from(text(from, "path").unwrap_or_default())
    }

    pub(super) fn runtime(from: &Value) -> AgentRuntimeState {
        let executable = executable(from);
        let version = text(from, "version");
        let cli = match from["cli"].as_str() {
            Some("ready") => CliState::Ready {
                executable,
                version: version.unwrap_or_default(),
                account: text(from, "account"),
            },
            Some("signed_out") => CliState::SignedOut {
                executable,
                version,
            },
            Some("missing") => CliState::Missing,
            Some("no_git") => CliState::NoGitBash,
            Some("down") => CliState::Failed(text(from, "error").unwrap_or_default()),
            _ => CliState::Checking,
        };
        let models = from["models"].as_array().into_iter().flatten();
        AgentRuntimeState {
            cli,
            tier: text(from, "tier"),
            models: models.filter_map(model).collect(),
            ..AgentRuntimeState::default()
        }
    }

    pub(super) fn invented(facts: AgentFacts, from: &Value) -> AgentFacts {
        let executable = executable(from);
        let limits = RateLimits {
            status: LimitStatus::Allowed,
            five_hour: limit(&from["five_hour"]),
            seven_day: limit(&from["seven_day"]),
            groups: Vec::new(),
        };
        AgentFacts {
            runtime: runtime(from),
            limits: limits.five_hour.is_some().then_some(limits),
            found: (!executable.as_os_str().is_empty()).then_some(executable),
            ..facts
        }
    }
}
