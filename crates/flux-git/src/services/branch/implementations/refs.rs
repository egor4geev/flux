use crate::services::branch::{Ref, Refs};

impl Refs {
    pub fn current(&self) -> Option<&Ref> {
        self.local.iter().find(|branch| branch.current)
    }

    pub fn local(&self, name: &str) -> Option<&Ref> {
        self.local.iter().find(|branch| branch.name == name)
    }

    pub fn remote(&self, name: &str) -> Option<&Ref> {
        self.remote.iter().find(|branch| branch.name == name)
    }

    /// A branch or tag pointing at `oid` (local branches first): to name a commit ("the rebase is
    /// onto origin/main").
    pub fn name_of(&self, oid: &str) -> Option<&str> {
        self.local
            .iter()
            .chain(&self.remote)
            .chain(&self.tags)
            .find(|reference| reference.oid == oid)
            .map(|reference| reference.name.as_str())
    }
}
