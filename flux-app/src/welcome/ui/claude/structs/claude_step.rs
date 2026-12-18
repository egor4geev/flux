use std::collections::HashMap;

use gpui::{Subscription, Task};

use crate::agents::AgentRuntimeState;
use crate::welcome::ui::claude::InlineTerminal;

pub struct ClaudeStep {
    /// Probed runtime state per registered agent ID.
    pub(in crate::welcome::ui::claude) states: HashMap<String, AgentRuntimeState>,
    /// Agents that have answered at least once (so a later Ready notifies open Flux windows).
    pub(in crate::welcome::ui::claude) answered: HashMap<String, bool>,
    /// Active inline terminal for login or install, plus its title and target agent ID.
    pub(in crate::welcome::ui::claude) terminal: Option<InlineTerminal>,
    /// Waiting for sign-in on `terminal_agent`.
    pub(in crate::welcome::ui::claude) signing_in: bool,
    /// Sign-in completed: close the inline terminal on the next frame.
    pub(in crate::welcome::ui::claude) terminal_done: bool,
    pub(in crate::welcome::ui::claude) _checks: HashMap<String, Task<()>>,
    pub(in crate::welcome::ui::claude) _sign_in: Option<Task<()>>,
    pub(in crate::welcome::ui::claude) _terminal_events: Option<Subscription>,
    /// Per-agent region refusal shown when Sign In is blocked by Country Check.
    pub(in crate::welcome::ui::claude) region_refusal:
        Option<(String, crate::base::region_guard::Refusal)>,
    pub(in crate::welcome::ui::claude) _subscriptions: Vec<Subscription>,
}
