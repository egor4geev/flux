use flux_git::LogCommit;

use crate::model::log::view::Reach;

impl Reach {
    pub(crate) fn from_head(head: Option<&str>) -> Self {
        Self {
            head: head.map(str::to_string),
            awaited: head.map(str::to_string).into_iter().collect(),
            rows: Vec::new(),
        }
    }

    /// The next page of the log.
    pub(crate) fn extend(&mut self, commits: &[LogCommit]) {
        for commit in commits {
            let mine = self.awaited.remove(&commit.oid);
            if mine {
                self.awaited.extend(commit.parents.iter().cloned());
            }
            self.rows.push(mine);
        }
    }

    /// Whether the commit in this row is in HEAD's history; while HEAD itself hasn't come, nobody knows.
    pub(crate) fn mine(&self, row: usize) -> Option<bool> {
        let head = self.head.as_ref()?;
        let known = !self.awaited.contains(head);
        self.rows.get(row).copied().filter(|_| known)
    }

    /// It is another branch's commit.
    pub(crate) fn foreign(&self, row: usize) -> bool {
        self.mine(row) == Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(oid: &str, parents: &[&str]) -> LogCommit {
        LogCommit {
            oid: oid.into(),
            parents: parents.iter().map(|parent| parent.to_string()).collect(),
            summary: String::new(),
            author: String::new(),
            author_email: String::new(),
            author_time: 0,
            committer: String::new(),
            commit_time: 0,
        }
    }

    #[test]
    fn head_s_history_goes_on_over_the_pages() {
        // HEAD is `m`, a merge of `a` and `b`; `x` is somebody else's branch from `a`.
        let first = [commit("x", &["a"]), commit("m", &["a", "b"])];
        let second = [commit("b", &["r"]), commit("a", &["r"]), commit("r", &[])];
        let mut reach = Reach::from_head(Some("m"));
        reach.extend(&first[..1]);
        assert!(!reach.foreign(0), "HEAD hasn't come yet");
        reach.extend(&first[1..]);
        reach.extend(&second);
        let rows: Vec<bool> = (0..5).map(|row| reach.foreign(row)).collect();
        assert_eq!(rows, [true, false, false, false, false]);
        assert!(!reach.foreign(9));
    }
}
