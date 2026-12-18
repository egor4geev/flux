use gpui::{Entity, Subscription};

use crate::base::prompt_input::PromptInput;

/// A multi-line field and the subscription to its changes.
pub(in crate::plugins::ui::settings) struct Lines {
    pub(in crate::plugins::ui::settings) input: Entity<PromptInput>,
    pub(in crate::plugins::ui::settings) _subscription: Subscription,
}
