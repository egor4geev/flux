use flux_git::{Operation, RepoState};

use crate::model::operation::{Banner, BannerAction};
use flux_base::i18n::{tr, trf, trn};

impl Banner {
    /// The banner of `operation`; `None` — nothing is in progress. `current` — the current branch (or a short hash),
    /// `conflicts` — how many files of the repository are in conflict, `name_of` names a commit by a branch or a tag
    /// pointing at it.
    pub(crate) fn new(
        operation: &Operation,
        current: &str,
        conflicts: usize,
        name_of: impl Fn(&str) -> Option<String>,
    ) -> Option<Self> {
        let actions = actions(operation.state, conflicts)?;
        let text = match (conflicts, operation.state) {
            (0, RepoState::Merging) => tr("Commit to finish the merge").to_string(),
            (0, _) => tr("There are no conflicts: the operation can go on").to_string(),
            (count, _) => trn(count, "{n} file with conflicts", "{n} files with conflicts"),
        };
        Some(Self {
            title: title(operation, current, name_of),
            step: operation.step.filter(|(_, total)| *total > 1),
            text,
            conflicts: conflicts > 0,
            actions,
        })
    }

    /// How much of the operation is done, from 0 to 1.
    pub(crate) fn share(&self) -> Option<f32> {
        self.step
            .map(|(step, total)| step as f32 / total.max(1) as f32)
    }
}

/// The buttons of an operation: a merge is finished by its commit, so it has nothing to continue, and only a rebase
/// can leave a commit out.
fn actions(state: RepoState, conflicts: usize) -> Option<Vec<BannerAction>> {
    use BannerAction::*;
    let mut actions = Vec::new();
    if conflicts > 0 {
        actions.push(Resolve);
    }
    match state {
        RepoState::Normal | RepoState::Bisecting => return None,
        RepoState::Merging => {}
        RepoState::Rebasing | RepoState::CherryPicking | RepoState::Reverting => {
            if conflicts == 0 {
                actions.push(Continue);
            }
        }
    }
    if state == RepoState::Rebasing {
        actions.push(Skip);
    }
    actions.push(Abort);
    Some(actions)
}

fn title(operation: &Operation, current: &str, name_of: impl Fn(&str) -> Option<String>) -> String {
    let short = |oid: &str| oid.chars().take(7).collect::<String>();
    let commit = |oid: &Option<String>| -> String {
        oid.as_deref()
            .map(|oid| name_of(oid).unwrap_or_else(|| short(oid)))
            .unwrap_or_default()
    };
    match operation.state {
        RepoState::Merging => {
            let incoming = operation
                .incoming_name
                .clone()
                .unwrap_or_else(|| commit(&operation.incoming));
            trf("Merging {0} into {1}", &[&incoming, &current])
        }
        RepoState::Rebasing => {
            let branch = operation
                .rebase_branch
                .clone()
                .unwrap_or_else(|| tr("detached HEAD").to_string());
            trf(
                "Rebasing {0} onto {1}",
                &[&branch, &commit(&operation.rebase_onto)],
            )
        }
        RepoState::CherryPicking => trf("Cherry-picking {0}", &[&commit(&operation.incoming)]),
        RepoState::Reverting => trf("Reverting {0}", &[&commit(&operation.incoming)]),
        RepoState::Normal | RepoState::Bisecting => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use BannerAction::*;

    fn banner(operation: Operation, conflicts: usize) -> Option<Banner> {
        let name_of = |oid: &str| (oid == "beef00001111").then(|| "origin/main".to_string());
        Banner::new(&operation, "main", conflicts, name_of)
    }

    fn rebasing(step: Option<(u32, u32)>) -> Operation {
        Operation {
            state: RepoState::Rebasing,
            rebase_branch: Some("feature".into()),
            rebase_onto: Some("beef00001111".into()),
            step,
            ..Default::default()
        }
    }

    #[test]
    fn a_merge_is_finished_by_its_commit() {
        let merging = Operation {
            state: RepoState::Merging,
            incoming: Some("abc1234567".into()),
            incoming_name: Some("feature/x".into()),
            ..Default::default()
        };
        let stopped = banner(merging.clone(), 2).unwrap();
        assert_eq!(stopped.title, "Merging feature/x into main");
        assert_eq!(stopped.text, "2 files with conflicts");
        assert_eq!(stopped.actions, [Resolve, Abort]);
        assert!(stopped.conflicts);
        let ready = banner(merging, 0).unwrap();
        assert_eq!(ready.text, "Commit to finish the merge");
        assert_eq!(ready.actions, [Abort]);
        assert!(!ready.conflicts);
    }

    #[test]
    fn a_rebase_says_where_it_is_and_can_skip() {
        let stopped = banner(rebasing(Some((2, 5))), 1).unwrap();
        assert_eq!(stopped.title, "Rebasing feature onto origin/main");
        assert_eq!(stopped.step, Some((2, 5)));
        assert_eq!(stopped.share(), Some(0.4));
        assert_eq!(stopped.text, "1 file with conflicts");
        assert_eq!(stopped.actions, [Resolve, Skip, Abort]);
        let ready = banner(rebasing(Some((2, 5))), 0).unwrap();
        assert_eq!(ready.actions, [Continue, Skip, Abort]);
        // One commit needs no "1 of 1".
        assert_eq!(banner(rebasing(Some((1, 1))), 0).unwrap().step, None);
    }

    #[test]
    fn a_cherry_pick_and_a_revert_go_on_or_stop() {
        for (state, title) in [
            (RepoState::CherryPicking, "Cherry-picking 0123456"),
            (RepoState::Reverting, "Reverting 0123456"),
        ] {
            let operation = Operation {
                state,
                incoming: Some("0123456789".into()),
                ..Default::default()
            };
            let ready = banner(operation.clone(), 0).unwrap();
            assert_eq!(ready.title, title);
            assert_eq!(ready.actions, [Continue, Abort]);
            assert_eq!(banner(operation, 1).unwrap().actions, [Resolve, Abort]);
        }
        assert_eq!(banner(Operation::default(), 1), None);
    }
}
