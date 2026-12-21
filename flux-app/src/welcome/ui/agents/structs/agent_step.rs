use std::collections::HashMap;

use gpui::{Subscription, Task};

use crate::agents::AgentRuntimeState;
use crate::welcome::ui::agents::InlineTerminal;

pub struct AgentStep {
    /// Probed runtime state per registered agent ID.
    pub(in crate::welcome::ui::agents) states: HashMap<String, AgentRuntimeState>,
    /// Agents that have answered at least once (so a later Ready notifies open Flux windows).
    pub(in crate::welcome::ui::agents) answered: HashMap<String, bool>,
    /// Active inline terminal for login or install, plus its title and target agent ID.
    pub(in crate::welcome::ui::agents) terminal: Option<InlineTerminal>,
    /// Waiting for sign-in on `terminal_agent`.
    pub(in crate::welcome::ui::agents) signing_in: bool,
    /// Sign-in completed: close the inline terminal on the next frame.
    pub(in crate::welcome::ui::agents) terminal_done: bool,
    pub(in crate::welcome::ui::agents) _checks: HashMap<String, Task<()>>,
    pub(in crate::welcome::ui::agents) _sign_in: Option<Task<()>>,
    pub(in crate::welcome::ui::agents) _terminal_events: Option<Subscription>,
    /// Per-agent region refusal shown when Sign In is blocked by Country Check.
    pub(in crate::welcome::ui::agents) region_refusal:
        Option<(String, crate::base::region_guard::Refusal)>,
    pub(in crate::welcome::ui::agents) _subscriptions: Vec<Subscription>,
}
