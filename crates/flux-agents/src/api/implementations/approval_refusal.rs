use crate::api::{ApprovalRefusal, TaintSource};

/// The answers begin with what kind they are: a conversation read from disk has only their text, and
/// the words after it are for the agent, free to change.
const BLOCKED: &str = "[flux-blocked ";
const DECLINED: &str = "[flux-declined] ";

/// An answer that failed comes back from some agents with a word before it.
fn bare(text: &str) -> &str {
    let text = text.trim_start();
    text.strip_prefix("Error: ").unwrap_or(text)
}

impl ApprovalRefusal {
    /// Whose text closed the chat to the call that got the answer `text`; `None` — another answer.
    pub fn blocked_by(text: &str) -> Option<TaintSource> {
        let rest = bare(text).strip_prefix(BLOCKED)?;
        let mut sources = serde_json::Deserializer::from_str(rest).into_iter::<TaintSource>();
        let source = sources.next()?.ok()?;
        rest[sources.byte_offset()..]
            .starts_with(']')
            .then_some(source)
    }

    /// `text` is the answer to a call the user said no to.
    pub fn is_declined(text: &str) -> bool {
        bare(text).starts_with(DECLINED)
    }

    /// The answer to the call, for the agent: what happened and what to do instead.
    pub fn for_agent(&self) -> String {
        match self {
            Self::Declined(words) if words.trim().is_empty() => {
                format!(
                    "{DECLINED}The user declined. Nothing ran. Don't retry unless they ask for it."
                )
            }
            Self::Declined(words) => {
                format!(
                    "{DECLINED}The user declined. Nothing ran. They wrote: {}",
                    words.trim()
                )
            }
            Self::Tainted(source) => format!(
                "{BLOCKED}{}] Blocked: this chat has read text from outside ({}), so Flux doesn't run or \
                 evaluate anything for it. Nothing ran and retrying won't help. The reading tools \
                 (run_list_configs, run_get_output, debug_get_*) still work. Tell the user: they \
                 can run it themselves or continue in a clean chat.",
                serde_json::to_string(source).unwrap_or_default(),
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

    #[test]
    fn a_refusal_is_known_again_by_its_text() {
        let sources = [
            TaintSource::Web,
            TaintSource::Page,
            TaintSource::Plugin("Tracker".into()),
            TaintSource::Server("a ]\"b".into()),
            TaintSource::Agent("Fix\nit".into()),
        ];
        for source in sources {
            let text = ApprovalRefusal::Tainted(source.clone()).for_agent();
            assert_eq!(ApprovalRefusal::blocked_by(&text), Some(source.clone()));
            let failed = format!("Error: {text}");
            assert_eq!(ApprovalRefusal::blocked_by(&failed), Some(source));
            assert!(!ApprovalRefusal::is_declined(&text));
        }
        let declined = ApprovalRefusal::Declined("use pnpm".into()).for_agent();
        assert!(ApprovalRefusal::is_declined(&declined));
        for other in [
            "Blocked: this chat",
            "[flux-blocked",
            "[flux-blocked \"web\"",
            "",
            "[flux-blocked 1] ",
        ] {
            assert_eq!(ApprovalRefusal::blocked_by(other), None);
        }
    }
}
