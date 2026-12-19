//! The labels of branches and tags as data: the refs of a section, the labels of each commit.

use std::collections::HashMap;

use flux_git::{RefKind, Refs};

use crate::git::model::log::view::Label;

/// The refs a section of the branches pane lists.
pub(in crate::git) fn section_refs(refs: &Refs, kind: RefKind) -> &[flux_git::Ref] {
    match kind {
        RefKind::Local => &refs.local,
        RefKind::Remote => &refs.remote,
        RefKind::Tag => &refs.tags,
    }
}

/// The labels of each commit (by hash) from a repository's refs: the current branch first, then
/// local, remote, tags.
pub(in crate::git) fn commit_labels(refs: &Refs) -> HashMap<String, Vec<Label>> {
    let mut labels: HashMap<String, Vec<Label>> = HashMap::new();
    let mut add = |oid: &str, label: Label| labels.entry(oid.to_string()).or_default().push(label);
    for reference in refs.local.iter().chain(&refs.remote).chain(&refs.tags) {
        add(
            &reference.oid,
            Label {
                name: reference.name.clone().into(),
                kind: reference.kind,
                current: reference.current,
            },
        );
    }
    // Current branch first, then local, remote, tags.
    for list in labels.values_mut() {
        list.sort_by_key(|label| {
            (
                !label.current,
                match label.kind {
                    RefKind::Local => 0,
                    RefKind::Remote => 1,
                    RefKind::Tag => 2,
                },
            )
        });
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
    }
}
