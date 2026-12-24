use flux_git::RefKind;

use crate::model::log::commit_actions::{Applicable, CommitAction, MenuItem};

/// Branches and tags of the commit offered for a checkout.
const MOST_REFS: usize = 3;

/// The menu of the chosen commits, top to bottom. What can't be done now is there and gray; what makes no sense for
/// their number (one commit or several) isn't there. `refs` — the branches and tags on the commit, without the current
/// branch.
pub(crate) fn menu_items(can: &Applicable, refs: &[(String, RefKind)]) -> Vec<MenuItem> {
    use CommitAction::*;
    // Rewriting history needs a branch that has the commits, nothing in progress and no merges among them. Whether it
    // has them isn't always known: then the operation itself says.
    let own = can.in_head != Some(false);
    let rewrite = can.idle && can.on_branch && !can.has_merge && own;
    let one = can.single;
    let refs = refs
        .iter()
        .take(MOST_REFS)
        .map(|(name, kind)| (CheckoutRef(name.clone(), *kind), can.idle, one));
    let groups: [Vec<(CommitAction, bool, bool)>; 6] = [
        vec![(CopyHash, true, true)],
        vec![
            (CherryPick, can.idle && can.in_head != Some(true), true),
            (CompareWithLocal, true, one),
        ],
        [(Checkout, true, one)]
            .into_iter()
            .chain(refs)
            .chain([(NewBranch, true, one), (NewTag, true, one)])
            .collect(),
        vec![
            (Reset, can.idle, one),
            (Revert, can.idle && !can.has_merge && own, true),
            (Undo, rewrite && can.is_head && can.has_parent, one),
        ],
        vec![
            (Reword, rewrite, one),
            (Fixup, rewrite, !one),
            (Squash, rewrite, !one),
            (Drop, rewrite, true),
            (Rebase, rewrite, one),
        ],
        vec![(Parent, can.has_parent, one)],
    ];
    let mut items: Vec<MenuItem> = Vec::new();
    for group in groups {
        let first = items.len();
        for (action, enabled, shown) in group {
            if shown {
                items.push(MenuItem {
                    action,
                    enabled,
                    starts_group: first > 0 && items.len() == first,
                });
            }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::i18n::tr;

    const HEAD: Applicable = Applicable {
        single: true,
        idle: true,
        on_branch: true,
        has_merge: false,
        is_head: true,
        has_parent: true,
        in_head: Some(true),
    };

    fn enabled(can: &Applicable) -> Vec<CommitAction> {
        menu_items(can, &[])
            .into_iter()
            .filter(|item| item.enabled)
            .map(|item| item.action)
            .collect()
    }

    #[test]
    fn head_can_be_undone_and_isn_t_cherry_picked() {
        use CommitAction::*;
        let items = menu_items(&HEAD, &[]);
        let actions: Vec<_> = items.iter().map(|item| item.action.clone()).collect();
        assert_eq!(
            actions,
            [
                CopyHash,
                CherryPick,
                CompareWithLocal,
                Checkout,
                NewBranch,
                NewTag,
                Reset,
                Revert,
                Undo,
                Reword,
                Drop,
                Rebase,
                Parent
            ]
        );
        let gray: Vec<_> = items.iter().filter(|item| !item.enabled).collect();
        assert_eq!(gray.len(), 1);
        assert_eq!(gray[0].action, CherryPick);
        let groups: Vec<_> = items.iter().filter(|item| item.starts_group).collect();
        assert_eq!(groups.len(), 5);
    }

    #[test]
    fn another_branch_s_commit_is_taken_but_not_rewritten() {
        use CommitAction::*;
        let foreign = Applicable {
            is_head: false,
            in_head: Some(false),
            ..HEAD
        };
        let actions = enabled(&foreign);
        assert!(actions.contains(&CherryPick) && actions.contains(&Reset));
        assert!(!actions.contains(&Reword) && !actions.contains(&Revert));
        // A filtered log doesn't know whose it is: git will say.
        let unknown = Applicable {
            in_head: None,
            ..foreign
        };
        let actions = enabled(&unknown);
        assert!(actions.contains(&CherryPick) && actions.contains(&Reword));
    }

    #[test]
    fn a_merge_or_an_operation_in_progress_stops_the_rewriting() {
        use CommitAction::*;
        let merge = Applicable {
            has_merge: true,
            ..HEAD
        };
        assert!(!enabled(&merge).contains(&Drop));
        let busy = Applicable {
            idle: false,
            in_head: None,
            ..HEAD
        };
        let actions = enabled(&busy);
        assert!(!actions.contains(&CherryPick) && !actions.contains(&Reset));
        assert!(actions.contains(&NewTag));
        let detached = Applicable {
            on_branch: false,
            ..HEAD
        };
        assert!(!enabled(&detached).contains(&Undo));
    }

    #[test]
    fn several_commits_have_their_own_entries_and_labels() {
        use CommitAction::*;
        let several = Applicable {
            single: false,
            is_head: false,
            ..HEAD
        };
        let actions: Vec<_> = menu_items(&several, &[("dev".into(), RefKind::Local)])
            .into_iter()
            .map(|item| item.action)
            .collect();
        assert_eq!(actions, [CopyHash, CherryPick, Revert, Fixup, Squash, Drop]);
        assert_eq!(Revert.label(true), tr("Revert Commits"));
        assert_eq!(Revert.label(false), tr("Revert Commit"));
        assert_ne!(Drop.label(true), Drop.label(false));
    }

    #[test]
    fn branches_on_the_commit_are_offered_three_at_most() {
        let refs: Vec<_> = ["a", "b", "c", "d"]
            .map(|name| (name.to_string(), RefKind::Local))
            .to_vec();
        let items = menu_items(&HEAD, &refs);
        let offered = items
            .iter()
            .filter(|item| matches!(item.action, CommitAction::CheckoutRef(..)));
        assert_eq!(offered.count(), 3);
    }
}
