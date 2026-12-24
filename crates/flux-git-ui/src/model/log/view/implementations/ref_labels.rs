//! The labels of branches and tags as data: those of one commit and of all of them.

use std::collections::HashMap;

use flux_git::{RefKind, Refs};

use crate::model::log::view::Label;

/// The labels of one commit, in the same order.
pub(crate) fn labels_at(refs: &Refs, oid: &str) -> Vec<Label> {
    let mut labels: Vec<Label> = refs
        .local
        .iter()
        .chain(&refs.remote)
        .chain(&refs.tags)
        .filter(|reference| reference.oid == oid)
        .map(label_of)
        .collect();
    labels.sort_by_key(label_order);
    labels
}

fn label_of(reference: &flux_git::Ref) -> Label {
    Label {
        name: reference.name.clone().into(),
        kind: reference.kind,
        current: reference.current,
    }
}

/// The current branch, then local ones, remote ones, tags.
fn label_order(label: &Label) -> (bool, u8) {
    let kind = match label.kind {
        RefKind::Local => 0,
        RefKind::Remote => 1,
        RefKind::Tag => 2,
    };
    (!label.current, kind)
}

/// The labels of each commit (by hash) from a repository's refs: the current branch first, then
/// local, remote, tags.
pub(crate) fn commit_labels(refs: &Refs) -> HashMap<String, Vec<Label>> {
    let mut labels: HashMap<String, Vec<Label>> = HashMap::new();
    for reference in refs.local.iter().chain(&refs.remote).chain(&refs.tags) {
        labels
            .entry(reference.oid.clone())
            .or_default()
            .push(label_of(reference));
    }
    for list in labels.values_mut() {
        list.sort_by_key(label_order);
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(kind: RefKind, name: &str, oid: &str, current: bool) -> flux_git::Ref {
        flux_git::Ref {
            kind,
            name: name.into(),
            remote: None,
            oid: oid.into(),
            upstream: None,
            ahead: 0,
            behind: 0,
            upstream_gone: false,
            current,
            time: 0,
            subject: String::new(),
        }
    }

    #[test]
    fn a_commit_lists_the_current_branch_first_then_local_remote_tags() {
        let refs = Refs {
            local: vec![
                reference(RefKind::Local, "dev", "c1", false),
                reference(RefKind::Local, "main", "c1", true),
            ],
            remote: vec![reference(RefKind::Remote, "origin/main", "c1", false)],
            tags: vec![reference(RefKind::Tag, "v1", "c1", false)],
            ..Refs::default()
        };
        let labels = commit_labels(&refs);
        let names: Vec<&str> = labels["c1"]
            .iter()
            .map(|label| label.name.as_ref())
            .collect();
        assert_eq!(names, ["main", "dev", "origin/main", "v1"]);
        let one: Vec<_> = labels_at(&refs, "c1").into_iter().map(|l| l.name).collect();
        assert_eq!(one, names);
        assert!(labels_at(&refs, "c2").is_empty());
    }
}
