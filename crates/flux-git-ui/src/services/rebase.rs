//! Reading for the rebase flows and how a rewrite ended, with git, in the store's background
//! tasks.

use flux_git::{GitError, Outcome, RebaseAction, RebaseEntry};

use crate::model::rebase::{Ended, Loaded, MeldPlan, Row};

/// Reads the plan from `oid` up to HEAD with every commit's message, author and date.
pub(crate) fn load_plan(repo: &flux_git::Repo, oid: &str) -> Result<Loaded, GitError> {
    let plan = flux_git::rebase::rebase_plan(repo, oid)?;
    let onto = flux_git::branch::resolve(repo, &format!("{oid}^"))?;
    let mut rows = Vec::with_capacity(plan.len());
    for entry in plan.into_iter().rev() {
        let details = flux_git::log::commit_details(repo, &entry.oid)?;
        rows.push(Row {
            oid: entry.oid,
            summary: entry.summary,
            action: RebaseAction::Pick,
            message: None,
            edited: false,
            full: details.message,
            author: details.commit.author,
            time: details.commit.author_time,
        });
    }
    Ok(Loaded {
        rows,
        onto,
        onto_name: None,
    })
}

/// The plan of the commits HEAD has and `onto` doesn't, to go on top of `onto`.
pub(crate) fn load_plan_onto(repo: &flux_git::Repo, onto: &str) -> Result<Loaded, GitError> {
    let own = repo
        .git()
        .read_only()
        .args(["rev-list", "--reverse", "--topo-order"])
        .arg(format!("{onto}..HEAD"))
        .output_string()?;
    let oldest = own.lines().next().unwrap_or("HEAD");
    let mut loaded = load_plan(repo, oldest)?;
    loaded.onto = flux_git::branch::resolve(repo, onto)?;
    loaded.onto_name = Some(onto.to_string());
    Ok(loaded)
}

pub(crate) fn ended(repo: &flux_git::Repo, outcome: Outcome) -> Ended {
    let conflicts = repo
        .git()
        .read_only()
        .args(["diff", "--name-only", "--diff-filter=U"])
        .output_string()
        .is_ok_and(|files| !files.trim().is_empty());
    Ended {
        outcome,
        operation: flux_git::operation(repo),
        conflicts,
    }
}

pub(crate) fn read_meld(
    repo: &flux_git::Repo,
    target: &str,
    oids: &[String],
) -> Result<MeldPlan, GitError> {
    // The oldest of `oids` is the last one; the target may be older still.
    let oldest = oids.last().map(String::as_str).unwrap_or(target);
    let mut from = oldest.to_string();
    let mut plan = flux_git::rebase::rebase_plan(repo, oldest)?;
    if !plan.iter().any(|entry| entry.oid == target) {
        from = target.to_string();
        plan = flux_git::rebase::rebase_plan(repo, target)?;
    }
    let onto = flux_git::branch::resolve(repo, &format!("{from}^"))?;
    // The target's message first, then the others oldest first.
    let mut messages = Vec::new();
    for entry in &plan {
        if entry.oid == target || oids.contains(&entry.oid) {
            let message = flux_git::log::commit_details(repo, &entry.oid)?.message;
            if entry.oid == target {
                messages.insert(0, message);
            } else {
                messages.push(message);
            }
        }
    }
    Ok(MeldPlan {
        plan,
        onto,
        messages,
    })
}

/// The plan from `oldest` up to HEAD and the commit it goes onto, for Drop Commits; runs in
/// `GitStore::read`'s background task.
pub(crate) fn read_drop_plan(
    repo: &flux_git::Repo,
    oldest: &str,
) -> Result<(Vec<RebaseEntry>, Option<String>), GitError> {
    let plan = flux_git::rebase::rebase_plan(repo, oldest)?;
    let onto = flux_git::branch::resolve(repo, &format!("{oldest}^"))?;
    Ok((plan, onto))
}
