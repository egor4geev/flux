use crate::api::ApprovalRefusal;

impl ApprovalRefusal {
    /// The answer to the call, for the agent: what happened and what to do instead.
    pub fn for_agent(&self) -> String {
        match self {
            Self::Declined(words) if words.trim().is_empty() => {
                "The user declined. Nothing ran. Don't retry unless they ask for it.".into()
            }
            Self::Declined(words) => {
                format!(
                    "The user declined. Nothing ran. They wrote: {}",
                    words.trim()
                )
            }
            Self::Tainted(source) => format!(
                "Blocked: this chat has read text from outside ({}), so Flux doesn't run or \
                 evaluate anything for it. Nothing ran and retrying won't help. The reading tools \
                 (run_list_configs, run_get_output, debug_get_*) still work. Tell the user: they \
                 can run it themselves or continue in a clean chat.",
                source.for_agent()
            ),
            Self::NeverAsks => {
                "This chat's permission mode refuses whatever needs the user's approval. Nothing \
                 ran. Ask the user to switch the mode or to run it themselves."
                    .into()
            }
            Self::Unattended => "Running and debugging need an interactive chat.".into(),
            Self::Withdrawn => "The call was cancelled. Nothing ran.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::TaintSource;

    #[test]
    fn a_refusal_says_that_nothing_ran() {
        let refusals = [
            ApprovalRefusal::Declined(String::new()),
            ApprovalRefusal::Declined("use pnpm".into()),
            ApprovalRefusal::Tainted(TaintSource::Plugin("Tracker".into())),
            ApprovalRefusal::NeverAsks,
            ApprovalRefusal::Withdrawn,
        ];
        for refusal in refusals {
            let text = refusal.for_agent();
            assert!(text.contains("Nothing ran"), "{text}");
        }
        let blocked = ApprovalRefusal::Tainted(TaintSource::Web).for_agent();
        assert!(blocked.contains("a web page") && blocked.contains("clean chat"));
        let declined = ApprovalRefusal::Declined(" use pnpm ".into()).for_agent();
        assert!(declined.ends_with("They wrote: use pnpm"));
    }
}
