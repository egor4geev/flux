use crate::model::settings::SubagentWorktree;

impl SubagentWorktree {
    pub(in crate::model::settings) fn key(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Keep => "keep",
            Self::Delete => "delete",
        }
    }

    pub(in crate::model::settings) fn from_key(key: &str) -> Option<Self> {
        match key {
            "ask" => Some(Self::Ask),
            "keep" => Some(Self::Keep),
            "delete" => Some(Self::Delete),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{parse_file, to_json};

    #[test]
    fn missing_or_invalid_worktree_policy_asks() {
        for text in [
            "{}",
            r#"{"claude": {}}"#,
            r#"{"agents": {}}"#,
            r#"{"agents": {"subagent_worktree": "unknown"}}"#,
        ] {
            let settings = parse_file(text).unwrap();
            assert_eq!(settings.agents.subagent_worktree, SubagentWorktree::Ask);
        }
    }

    #[test]
    fn worktree_policy_round_trips_as_a_shared_setting() {
        for (key, policy) in [
            ("ask", SubagentWorktree::Ask),
            ("keep", SubagentWorktree::Keep),
            ("delete", SubagentWorktree::Delete),
        ] {
            let mut settings = parse_file("{}").unwrap();
            settings.agents.subagent_worktree = policy;
            let file = to_json(&settings);
            let written: serde_json::Value = serde_json::from_str(&file).unwrap();
            assert_eq!(written["agents"]["subagent_worktree"], key);
            assert_eq!(parse_file(&file).unwrap(), settings);
        }
    }
}
