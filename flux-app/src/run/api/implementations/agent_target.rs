use crate::run::api::AgentTarget;

impl AgentTarget {
    /// Why one click doesn't send anything; none — it does.
    pub(in crate::run) fn refusal(&self) -> Option<&str> {
        match self.chat {
            Some(_) => self.chat_refuses.as_deref(),
            None => self.new_refuses.as_deref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_chat_a_new_one_answers() {
        let why = Some("No agent is ready".to_string());
        let mut target = AgentTarget {
            new_refuses: why.clone(),
            ..Default::default()
        };
        assert_eq!(target.refusal(), why.as_deref());
        target.chat = Some((1.into(), "Fix parser".into()));
        assert_eq!(target.refusal(), None);
        target.chat_refuses = Some("Read-only".into());
        assert_eq!(target.refusal(), Some("Read-only"));
    }
}
