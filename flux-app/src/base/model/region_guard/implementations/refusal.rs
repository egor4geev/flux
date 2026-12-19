use crate::base::model::region_guard::{Refusal, country_label};
use crate::i18n::{tr, trf};

impl Refusal {
    /// Why, under a "blocked" title.
    pub fn reason(&self) -> String {
        match &self.country {
            Some(code) => trf("The IP address is in {0}.", &[&country_label(code)]),
            None => tr("Flux couldn't find out the country of the IP address.").to_string(),
        }
    }

    /// One sentence for a banner or a note in the chat, naming `agent_name`.
    pub fn message_for(&self, agent_name: &str) -> String {
        match &self.country {
            Some(code) => trf(
                "{0} is blocked: the IP address is in {1}.",
                &[&agent_name, &country_label(code)],
            ),
            None => trf(
                "{0} is blocked: Flux couldn't find out the country of the IP address.",
                &[&agent_name],
            ),
        }
    }
}
