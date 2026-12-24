use std::path::PathBuf;
use std::sync::Arc;

use flux_agent::{AgentFactory, RateLimits};

use crate::agents::AgentRuntimeState;
use crate::base::region_guard::Verdict;
use crate::base::settings::AgentConfig;

/// All that Settings say about an agent: what it is, what the user set and how it is now. The pages are
/// drawn from it alone, wherever it comes from.
#[derive(Clone)]
pub(in crate::frame::ui::settings_view) struct AgentFacts {
    pub(in crate::frame::ui::settings_view) factory: Arc<dyn AgentFactory>,
    pub(in crate::frame::ui::settings_view) config: AgentConfig,
    /// What its program answered last.
    pub(in crate::frame::ui::settings_view) runtime: AgentRuntimeState,
    pub(in crate::frame::ui::settings_view) limits: Option<RateLimits>,
    /// The limits are being asked for now.
    pub(in crate::frame::ui::settings_view) asking_limits: bool,
    /// Where its network route leads.
    pub(in crate::frame::ui::settings_view) verdict: Verdict,
    /// The country is being asked for now.
    pub(in crate::frame::ui::settings_view) asking_country: bool,
    /// The default agent.
    pub(in crate::frame::ui::settings_view) main: bool,
    /// Its own proxy was chosen, and there is no address yet.
    pub(in crate::frame::ui::settings_view) own_proxy: bool,
    /// The command that signs in, as the terminal takes it.
    pub(in crate::frame::ui::settings_view) login: Option<String>,
    /// Its program, when it was found.
    pub(in crate::frame::ui::settings_view) found: Option<PathBuf>,
}
