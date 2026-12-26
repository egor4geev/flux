use flux_agent::session::AgentSender;
use flux_agent::{EntryKind, Session, UserInput};

use crate::model::mailbox::{Envelope, EnvelopeKind, format_envelope_prompt};
use crate::model::session::AgentPrompt;

pub(in crate::model::session) const SUBAGENT_CONTEXT: &str = "You are a level-2 subagent. Do not spawn or manage other agents. Flux automatically delivers the final answer to each parent task back to your parent.";

/// The CLI saves the wire prompt. Recover its display-only label on reload after
/// checking the sender against Flux's own parent links. Never change turn routing.
pub(crate) fn restore_mailbox_prompts(
    session: &mut Session,
    parent: Option<&str>,
    mut is_child: impl FnMut(&str) -> bool,
) {
    for entry in &mut session.entries {
        if let EntryKind::User(user) = &mut entry.kind
            && user.sender.is_none()
            && let Some((sender, body)) = saved_prompt(&user.text, parent, &mut is_child)
        {
            user.sender = Some(sender);
            user.text = if parent.is_none() {
                display_replies(body, &mut is_child)
            } else {
                body.to_owned()
            };
        }
    }
}

fn saved_prompt<'a>(
    text: &'a str,
    parent: Option<&str>,
    is_child: &mut impl FnMut(&str) -> bool,
) -> Option<(AgentSender, &'a str)> {
    let text = text
        .strip_prefix(crate::model::session::SUBAGENT_CONTEXT)
        .and_then(|text| text.strip_prefix("\n\n"))
        .unwrap_or(text);
    if !text.starts_with('[') {
        return None;
    }
    let (header, body) = text.split_once(")]\n\n")?;
    let (sender, source) = header.rsplit_once("\" (session ")?;
    if source.is_empty() || source.contains(['\n', '\r']) {
        return None;
    }
    let label = if let Some(parent) = parent {
        if source != parent {
            return None;
        }
        let name = sender
            .strip_prefix("[Task from parent agent \"")
            .or_else(|| sender.strip_prefix("[Follow-up from parent agent \""))?;
        AgentSender::Parent(name.to_owned())
    } else {
        let name = sender.strip_prefix("[Reply from subagent \"")?;
        if !is_child(source) {
            return None;
        }
        AgentSender::Subagent(name.to_owned())
    };
    Some((label, body))
}

/// A batch is one CLI turn. Keep internal routing headers out of the transcript, without
/// interpreting markup inside each answer or changing the text sent to the model.
fn display_replies(text: &str, mut is_child: impl FnMut(&str) -> bool) -> String {
    let mut parts = text.split("\n\n");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        result.push_str("\n\n");
        if let Some(header) = part.strip_prefix("[Reply from subagent \"")
            && let Some((label, source)) = header
                .strip_suffix(")]")
                .and_then(|h| h.rsplit_once("\" (session "))
            && !source.is_empty()
            && !header.contains(['\n', '\r'])
            && is_child(source)
        {
            result.push_str(label);
        } else {
            result.push_str(part);
        }
    }
    result
}

impl AgentPrompt {
    pub(in crate::model::session) fn builder(text: String) -> Self {
        Self { text, sender: None }
    }

    pub(in crate::model::session) fn mailbox(envelope: Envelope) -> (UserInput, Self) {
        let text = format_envelope_prompt(&envelope);
        let sender = match envelope.kind {
            EnvelopeKind::ParentTask | EnvelopeKind::ParentFollowUp => {
                AgentSender::Parent(envelope.from_label)
            }
            EnvelopeKind::SubagentReply => AgentSender::Subagent(envelope.from_label),
        };
        let input = UserInput {
            text: if envelope.kind == EnvelopeKind::SubagentReply {
                display_replies(&envelope.body, |_| true)
            } else {
                envelope.body
            },
            ..UserInput::default()
        };
        (
            input,
            Self {
                text,
                sender: Some(sender),
            },
        )
    }

    pub(in crate::model::session) fn prepare(
        input: &UserInput,
        prompt: Option<Self>,
    ) -> (UserInput, Option<AgentSender>) {
        match prompt {
            Some(Self { text, sender }) => (
                UserInput {
                    text,
                    images: input.images.clone(),
                    priority: input.priority,
                },
                sender,
            ),
            None => (input.clone(), None),
        }
    }

    pub(in crate::model::session) fn unsent(
        inputs: Vec<(UserInput, Option<Self>)>,
    ) -> Vec<UserInput> {
        inputs.into_iter().map(|(input, _)| input).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::AgentId;
    use std::{path::PathBuf, time::SystemTime};

    #[test]
    fn display_preserves_answers_and_unknown_header_examples() {
        let wire = "First\n\n[Reply from subagent \"Review\" (session child)]\n\nSecond";
        assert_eq!(
            display_replies(wire, |id| id == "child"),
            "First\n\nReview\n\nSecond"
        );
        assert_eq!(display_replies(wire, |_| false), wire);
    }

    #[test]
    fn history_recovers_only_prompts_from_the_expected_sessions() {
        let mut session = Session::draft(AgentId::from("claude"), PathBuf::from("/project"));
        for kind in [
            EnvelopeKind::ParentTask,
            EnvelopeKind::ParentFollowUp,
            EnvelopeKind::SubagentReply,
        ] {
            let envelope = Envelope {
                kind,
                from_label: "Review \"UI\"".into(),
                from_session_id: "abc".into(),
                body: "Line 1\n\nLine 2".into(),
                answer: None,
                created_at: SystemTime::UNIX_EPOCH,
            };
            let mut wire = format_envelope_prompt(&envelope);
            if kind == EnvelopeKind::ParentTask {
                wire = format!("{SUBAGENT_CONTEXT}\n\n{wire}");
            }
            session.restore_user(None, wire.clone(), Vec::new(), None);
            restore_mailbox_prompts(&mut session, Some("other"), |_| false);
            restore_mailbox_prompts(&mut session, None, |_| false);
            let Some(EntryKind::User(entry)) = session.last_entry() else {
                panic!()
            };
            assert!(entry.sender.is_none());
            assert_eq!(entry.text, wire);

            let reply = kind == EnvelopeKind::SubagentReply;
            let parent = (!reply).then_some("abc");
            restore_mailbox_prompts(&mut session, parent, |child| child == "abc");
            let Some(EntryKind::User(entry)) = session.last_entry() else {
                panic!()
            };
            assert_eq!(entry.text, envelope.body);
            let expected = if reply {
                AgentSender::Subagent(envelope.from_label)
            } else {
                AgentSender::Parent(envelope.from_label)
            };
            assert_eq!(entry.sender.as_ref(), Some(&expected));
        }
    }

    #[test]
    fn only_mailbox_inputs_get_attribution_and_only_the_agent_reads_the_header() {
        let mut session = Session::draft(AgentId::from("claude"), PathBuf::from("/project"));
        for (kind, expected) in [
            (EnvelopeKind::ParentTask, AgentSender::Parent("Lead".into())),
            (
                EnvelopeKind::ParentFollowUp,
                AgentSender::Parent("Lead".into()),
            ),
            (
                EnvelopeKind::SubagentReply,
                AgentSender::Subagent("Lead".into()),
            ),
        ] {
            let (input, prompt) = AgentPrompt::mailbox(Envelope {
                kind,
                from_label: "Lead".into(),
                from_session_id: "abc".into(),
                body: "Review".into(),
                answer: None,
                created_at: SystemTime::UNIX_EPOCH,
            });
            let (sent, sender) = AgentPrompt::prepare(&input, Some(prompt));
            assert!(sent.text.contains("session abc"));
            session.push_user_from(None, &input, sender);
            let Some(EntryKind::User(entry)) = session.last_entry() else {
                panic!()
            };
            assert_eq!(entry.text, "Review");
            assert_eq!(entry.sender.as_ref(), Some(&expected));
            session.push_user(None, &sent);
            let Some(EntryKind::User(typed)) = session.last_entry() else {
                panic!()
            };
            assert!(typed.sender.is_none());
            assert_eq!(typed.text, sent.text);
        }
    }
}
