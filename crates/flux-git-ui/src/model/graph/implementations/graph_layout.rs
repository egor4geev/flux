use flux_git::LogCommit;

use crate::model::graph::{GraphLayout, GraphRow, Segment};

impl GraphLayout {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the next page of commits (newest first, a commit before its parents).
    pub fn extend(&mut self, commits: &[LogCommit]) {
        self.rows.reserve(commits.len());
        for commit in commits {
            let row = self.place(&commit.oid, &commit.parents);
            self.rows.push(row);
        }
    }

    /// Lays out one commit's row and leaves the lanes open below it. A lane stays where it is until the commit it waits
    /// for comes: only its last commit, a branch point or a merge draws a curve.
    fn place(&mut self, oid: &str, parents: &[String]) -> GraphRow {
        let before = std::mem::take(&mut self.open);
        let waits = |lane: &Option<String>| lane.as_deref() == Some(oid);
        // The first lane that waits for this commit is its node's; a branch head nobody waited for takes a free one.
        let node = before.iter().position(waits);
        let lane = node.unwrap_or_else(|| free_lane(&before, None));
        let mut lanes = before;
        let mut top = Vec::with_capacity(lanes.len());
        for (index, open) in lanes.iter_mut().enumerate() {
            if open.as_deref() == Some(oid) {
                top.push(segment(index, lane));
                *open = None;
            } else if open.is_some() {
                top.push(segment(index, index));
            }
        }
        let width = lanes.len().max(lane + 1);
        let mut bottom: Vec<Segment> = top
            .iter()
            .filter(|segment| segment.to != lane as u32)
            .copied()
            .collect();
        // The first parent goes on in the node's lane, even when another lane waits for it too: the two meet at the
        // parent. A merge's other parents join the lanes that wait for them or take free ones.
        for (order, parent) in parents.iter().enumerate() {
            let waiting = (order > 0)
                .then(|| lanes.iter().position(|open| open.as_ref() == Some(parent)))
                .flatten();
            let to = match (order, waiting) {
                (0, _) => lane,
                (_, Some(waiting)) => waiting,
                (_, None) => free_lane(&lanes, Some(lane)),
            };
            if lanes.len() <= to {
                lanes.resize(to + 1, None);
            }
            lanes[to] = Some(parent.clone());
            let joined = segment(lane, to);
            if !bottom.contains(&joined) {
                bottom.push(joined);
            }
        }
        while lanes.last().is_some_and(Option::is_none) {
            lanes.pop();
        }
        let width = width.max(lanes.len());
        self.open = lanes;
        self.width = self.width.max(width);
        GraphRow {
            lane,
            lanes: width,
            top,
            bottom,
        }
    }

    /// The most lanes a row has had so far.
    pub fn width(&self) -> usize {
        self.width
    }

    pub fn row(&self, index: usize) -> Option<&GraphRow> {
        self.rows.get(index)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

fn segment(from: usize, to: usize) -> Segment {
    Segment {
        from: from as u32,
        to: to as u32,
    }
}

/// The first lane nothing waits in, besides `taken`.
fn free_lane(lanes: &[Option<String>], taken: Option<usize>) -> usize {
    (0..lanes.len())
        .find(|lane| lanes[*lane].is_none() && Some(*lane) != taken)
        .unwrap_or_else(|| lanes.len().max(taken.map_or(0, |taken| taken + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(oid: &str, parents: &[&str]) -> LogCommit {
        LogCommit {
            oid: oid.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            summary: String::new(),
            author: String::new(),
            author_email: String::new(),
            author_time: 0,
            committer: String::new(),
            commit_time: 0,
        }
    }

    fn layout(commits: &[LogCommit]) -> GraphLayout {
        let mut graph = GraphLayout::new();
        graph.extend(commits);
        graph
    }

    fn lanes(graph: &GraphLayout) -> Vec<usize> {
        (0..graph.len())
            .map(|i| graph.row(i).unwrap().lane)
            .collect()
    }

    #[test]
    fn a_linear_history_is_one_lane() {
        let graph = layout(&[commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])]);
        assert_eq!(lanes(&graph), [0, 0, 0]);
        let first = graph.row(0).unwrap();
        assert_eq!(first.lanes, 1);
        assert!(first.top.is_empty(), "nothing above the newest commit");
        assert_eq!(first.bottom, [segment(0, 0)]);
        let root = graph.row(2).unwrap();
        assert_eq!(root.top, [segment(0, 0)]);
        assert!(root.bottom.is_empty());
    }

    #[test]
    fn a_branch_and_its_merge() {
        // m merges f into the main line: m(a2, f), f(a1), a2(a1), a1.
        let graph = layout(&[
            commit("m", &["a2", "f"]),
            commit("f", &["a1"]),
            commit("a2", &["a1"]),
            commit("a1", &[]),
        ]);
        assert_eq!(lanes(&graph), [0, 1, 0, 0]);
        let merge = graph.row(0).unwrap();
        // The first parent goes straight down, the second gets a new lane and a diagonal.
        assert_eq!(merge.bottom, [segment(0, 0), segment(0, 1)]);
        let branch = graph.row(1).unwrap();
        assert_eq!(branch.lanes, 2);
        // f's lane waits for a1, as does the main line: at a1 the branch's lane ends in the node.
        let fork = graph.row(3).unwrap();
        assert!(fork.top.contains(&segment(1, 0)), "{:?}", fork.top);
        assert_eq!(fork.lanes, 2);
        assert!(fork.bottom.is_empty());
    }

    #[test]
    fn several_branch_heads_get_their_own_lanes() {
        let graph = layout(&[
            commit("x", &["base"]),
            commit("y", &["base"]),
            commit("z", &["base"]),
            commit("base", &[]),
        ]);
        assert_eq!(lanes(&graph), [0, 1, 2, 0]);
        // y and z: their first parent is already waited for on lane 0 — they keep their own lanes
        // waiting for it until base.
        let base = graph.row(3).unwrap();
        assert_eq!(base.top.len(), 3);
        assert!(base.top.iter().all(|segment| segment.to == 0));
    }

    #[test]
    fn an_octopus_merge_opens_a_lane_per_parent() {
        let graph = layout(&[
            commit("o", &["a", "b", "c"]),
            commit("c", &["r"]),
            commit("b", &["r"]),
            commit("a", &["r"]),
            commit("r", &[]),
        ]);
        let octopus = graph.row(0).unwrap();
        assert_eq!(octopus.bottom.len(), 3);
        assert_eq!(octopus.lanes, 3);
        assert_eq!(lanes(&graph), [0, 2, 1, 0, 0]);
    }

    #[test]
    fn a_lane_stays_in_its_place_and_a_free_one_is_taken_again() {
        // Two branch heads; the left one ends at its root, the right one goes straight on; the next head comes into the
        // free lane.
        let graph = layout(&[
            commit("l", &["l0"]),
            commit("r", &["r0"]),
            commit("l0", &[]),
            commit("n", &["r0"]),
            commit("r0", &[]),
        ]);
        assert_eq!(lanes(&graph), [0, 1, 0, 0, 0]);
        let ended = graph.row(2).unwrap();
        assert_eq!(ended.bottom, [segment(1, 1)], "r's lane is where it was");
        let last = graph.row(4).unwrap();
        assert_eq!(last.top, [segment(0, 0), segment(1, 0)]);
        assert!(last.bottom.is_empty());
        assert_eq!(graph.width(), 2);
    }

    #[test]
    fn pages_lay_out_as_one() {
        let commits = [
            commit("m", &["a2", "f"]),
            commit("x", &["m"]),
            commit("f", &["a1"]),
            commit("a2", &["a1"]),
            commit("o", &["a1", "f2", "f3"]),
            commit("f2", &["a1"]),
            commit("f3", &["a0"]),
            commit("a1", &["a0"]),
            commit("a0", &[]),
        ];
        let whole = layout(&commits);
        for split in 0..commits.len() {
            let mut paged = GraphLayout::new();
            paged.extend(&commits[..split]);
            paged.extend(&commits[split..]);
            assert_eq!(paged.rows, whole.rows, "split at {split}");
        }
    }

    #[test]
    fn a_large_history_lays_out_quickly() {
        // 100k commits: a main line with a short branch merged every 10 commits.
        let mut commits = Vec::new();
        let count = 100_000;
        for i in (0..count).rev() {
            let oid = format!("c{i}");
            let parent = (i > 0).then(|| format!("c{}", i - 1));
            if i % 10 == 0 && i > 0 {
                commits.push(LogCommit {
                    parents: vec![parent.clone().unwrap(), format!("b{i}")],
                    ..commit(&oid, &[])
                });
                commits.push(commit(&format!("b{i}"), &[&format!("c{}", i - 1)]));
            } else {
                commits.push(LogCommit {
                    parents: parent.into_iter().collect(),
                    ..commit(&oid, &[])
                });
            }
        }
        let started = std::time::Instant::now();
        let graph = layout(&commits);
        let took = started.elapsed();
        assert_eq!(graph.len(), commits.len());
        assert!((0..graph.len()).all(|i| graph.row(i).unwrap().lanes <= 2));
        // Debug builds are slow; a release build takes a few tens of milliseconds.
        assert!(took.as_secs() < 5, "{took:?}");
    }
}
