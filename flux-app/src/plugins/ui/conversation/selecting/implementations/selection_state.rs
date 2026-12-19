use std::collections::HashMap;

use flux_plugin::api::ui::Message;

use crate::plugins::ui::conversation::selecting::{Selecting, selectable};

impl Selecting {
    /// The message is selected.
    pub(in crate::plugins::ui::conversation) fn has(&self, id: &str) -> bool {
        self.chosen.contains(id)
    }

    /// A message left the feed: it isn't selected any more.
    pub(in crate::plugins::ui::conversation) fn forget(&mut self, id: &str) {
        self.chosen.remove(id);
        if self.anchor.as_deref() == Some(id) {
            self.anchor = None;
        }
    }

    /// A click on `id` (`shift` — a ⇧-click) among the feed's messages in `order`: a click selects
    /// the message or clears it; a ⇧-click selects every message that can be between the one
    /// clicked last and this one, both included (a plain click when there was none).
    pub(in crate::plugins::ui::conversation) fn click(
        &mut self,
        id: &str,
        shift: bool,
        order: &[String],
        messages: &HashMap<String, Message>,
    ) {
        let can = |id: &String| messages.get(id).is_some_and(selectable);
        let from = self
            .anchor
            .as_ref()
            .filter(|_| shift)
            .and_then(|anchor| order.iter().position(|other| other == anchor));
        let to = order.iter().position(|other| other == id);
        match (from, to) {
            (Some(from), Some(to)) => {
                let run = &order[from.min(to)..=from.max(to)];
                self.chosen.extend(run.iter().filter(|id| can(id)).cloned());
            }
            _ if !messages.get(id).is_some_and(selectable) => return,
            _ => {
                if !self.chosen.remove(id) {
                    self.chosen.insert(id.to_string());
                }
            }
        }
        self.anchor = Some(id.to_string());
    }

    /// ⌘A: every loaded message that can be selected.
    pub(in crate::plugins::ui::conversation) fn all(
        &mut self,
        order: &[String],
        messages: &HashMap<String, Message>,
    ) {
        self.chosen.extend(
            order
                .iter()
                .filter(|id| messages.get(*id).is_some_and(selectable))
                .cloned(),
        );
    }

    /// The selected messages in the feed's order.
    pub(in crate::plugins::ui::conversation) fn in_order(&self, order: &[String]) -> Vec<String> {
        order
            .iter()
            .filter(|id| self.chosen.contains(*id))
            .cloned()
            .collect()
    }
}
