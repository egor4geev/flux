use gpui::{Entity, Subscription};

use crate::base::prompt_input::PromptInput;

/// A multi-line field and the subscription to its changes.
pub(in crate::ui::settings) struct Lines {
    pub(in crate::ui::settings) input: Entity<PromptInput>,
    pub(in crate::ui::settings) _subscription: Subscription,
}
