use crate::services::branch::Ref;

impl Ref {
    /// The name without the remote: "origin/feature/x" → "feature/x" (a local branch or a tag — as
    /// is).
    pub fn short_name(&self) -> &str {
        match &self.remote {
            Some(remote) => self
                .name
                .strip_prefix(remote.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or(&self.name),
            None => &self.name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::branch::RefKind;

    #[test]
    fn remote_branches_have_short_names() {
        let reference = Ref {
            kind: RefKind::Remote,
            name: "origin/feature/x".into(),
            remote: Some("origin".into()),
            oid: String::new(),
            upstream: None,
            ahead: 0,
            behind: 0,
            upstream_gone: false,
            current: false,
            time: 0,
            subject: String::new(),
        };
        assert_eq!(reference.short_name(), "feature/x");
    }
}
