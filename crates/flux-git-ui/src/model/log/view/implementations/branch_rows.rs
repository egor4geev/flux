//! The tree of branches as rows: everything, a detached HEAD, the local branches, the branches of each remote, the tags.

use std::collections::BTreeSet;
use std::ops::Range;

use flux_git::{Ref, RefKind, Refs};

use crate::model::log::view::BranchRow;
use flux_base::i18n::tr;

/// The key of the tags' section: closed at first, there may be hundreds.
pub(crate) const TAGS: &str = "tags";

/// `closed` — the keys of the sections the user closed.
pub(crate) fn branch_rows(refs: &Refs, closed: &BTreeSet<String>) -> Vec<BranchRow> {
    let mut rows = vec![BranchRow::All];
    if refs.current().is_none() {
        rows.push(BranchRow::Head);
    }
    let local: Vec<&Ref> = refs.local.iter().collect();
    push_section(&mut rows, "local", tr("Local"), &local, closed);
    let mut remotes: Vec<&str> = refs.remote.iter().map(remote_of).collect();
    remotes.sort_unstable();
    remotes.dedup();
    for remote in remotes {
        let branches: Vec<&Ref> = refs
            .remote
            .iter()
            .filter(|branch| remote_of(branch) == remote)
            .collect();
        push_section(
            &mut rows,
            &format!("remote/{remote}"),
            remote,
            &branches,
            closed,
        );
    }
    let tags: Vec<&Ref> = refs.tags.iter().collect();
    push_section(&mut rows, TAGS, tr("Tags"), &tags, closed);
    rows
}

fn remote_of(branch: &Ref) -> &str {
    branch.remote.as_deref().unwrap_or_default()
}

fn push_section(
    rows: &mut Vec<BranchRow>,
    key: &str,
    title: &str,
    refs: &[&Ref],
    closed: &BTreeSet<String>,
) {
    if refs.is_empty() {
        return;
    }
    let open = !closed.contains(key);
    rows.push(BranchRow::Section {
        key: key.to_string(),
        title: title.to_string(),
        count: refs.len(),
        open,
    });
    if open {
        rows.extend(refs.iter().map(|reference| {
            let short = reference
                .remote
                .as_ref()
                .and_then(|remote| reference.name.strip_prefix(remote.as_str()))
                .and_then(|name| name.strip_prefix('/'));
            BranchRow::Ref {
                name: reference.name.clone(),
                label: short.unwrap_or(&reference.name).to_string(),
                kind: reference.kind,
                current: reference.kind == RefKind::Local && reference.current,
            }
        }));
    }
}

/// Where the rows of the open section `key` are, for the motion of opening it.
pub(crate) fn section_rows(rows: &[BranchRow], key: &str) -> Option<Range<usize>> {
    let at = rows.iter().position(
        |row| matches!(row, BranchRow::Section { key: section, open: true, .. } if section == key),
    )?;
    let count = rows[at + 1..]
        .iter()
        .take_while(|row| matches!(row, BranchRow::Ref { .. }))
        .count();
    Some(at + 1..at + 1 + count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(kind: RefKind, remote: Option<&str>, name: &str, current: bool) -> Ref {
        Ref {
            kind,
            name: name.into(),
            remote: remote.map(String::from),
            oid: "c".into(),
            upstream: None,
            ahead: 0,
            behind: 0,
            upstream_gone: false,
            current,
            time: 0,
            subject: String::new(),
        }
    }

    fn refs(on_branch: bool) -> Refs {
        Refs {
            local: vec![
                reference(RefKind::Local, None, "dev", false),
                reference(RefKind::Local, None, "main", on_branch),
            ],
            remote: vec![
                reference(RefKind::Remote, Some("origin"), "origin/main", false),
                reference(RefKind::Remote, Some("fork"), "fork/x/y", false),
            ],
            tags: vec![reference(RefKind::Tag, None, "v1", false)],
            ..Refs::default()
        }
    }

    fn texts(rows: &[BranchRow]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                BranchRow::All => "*".into(),
                BranchRow::Head => "HEAD".into(),
                BranchRow::Section { key, count, .. } => format!("{key} {count}"),
                BranchRow::Ref { label, .. } => format!("  {label}"),
            })
            .collect()
    }

    #[test]
    fn every_remote_has_a_section_and_the_tags_come_closed() {
        let closed = BTreeSet::from([TAGS.to_string()]);
        let rows = branch_rows(&refs(true), &closed);
        assert_eq!(
            texts(&rows),
            [
                "*",
                "local 2",
                "  dev",
                "  main",
                "remote/fork 1",
                "  x/y",
                "remote/origin 1",
                "  main",
                "tags 1"
            ]
        );
        assert_eq!(section_rows(&rows, "local"), Some(2..4));
        assert_eq!(section_rows(&rows, TAGS), None);
    }

    #[test]
    fn a_detached_head_has_a_row() {
        let rows = branch_rows(&refs(false), &BTreeSet::new());
        assert_eq!(rows[1], BranchRow::Head);
        assert_eq!(texts(&rows).last().map(String::as_str), Some("  v1"));
    }
}
