use std::cmp::Reverse;
use std::path::Path;

use flux_board::gallery::{
    GalleryMatch, SavedBoardSummary, build_search_index, extract_snippet, find_case_insensitive,
};

use crate::search::model::file_finder::{BoardSearch, FileQuery};

const RECENT_LIMIT: usize = 4;
const LOCAL_LIMIT: usize = 7;
const OTHER_LIMIT: usize = 5;

impl BoardSearch {
    pub(in crate::search) fn new(boards: Vec<SavedBoardSummary>) -> Self {
        Self {
            index: build_search_index(&boards),
            boards,
            ..Self::default()
        }
    }

    pub(in crate::search) fn is_empty(&self) -> bool {
        self.boards.is_empty()
    }

    pub(in crate::search) fn counts(&self) -> (usize, usize) {
        (self.near, self.results.len() - self.near)
    }

    pub(in crate::search) fn get(
        &self,
        index: usize,
    ) -> Option<(&SavedBoardSummary, &GalleryMatch)> {
        let hit = self.results.get(index)?;
        Some((self.boards.get(hit.board_index)?, hit))
    }

    pub(in crate::search) fn update(&mut self, root: Option<&Path>, raw: &str, query: &FileQuery) {
        self.results.clear();
        self.near = 0;
        // A location (including a trailing colon) belongs exclusively to the file finder.
        if self.is_empty() || raw.trim() != query.path {
            return;
        }

        let needle = query.path.to_lowercase();
        let recent = needle.is_empty();
        let mut ranked = Vec::new();
        for (index, (board, entry)) in self.boards.iter().zip(&self.index).enumerate() {
            let other = !board.is_shared() && board.project_path.as_deref() != root;
            if recent && other {
                continue;
            }
            let date = if recent {
                board.effective_opened_at()
            } else {
                board.saved_at_unix
            };
            let rank = if recent || entry.title_lower.starts_with(&needle) {
                0
            } else if entry.title_lower.contains(&needle) {
                1
            } else if entry.meta_lower.contains(&needle) {
                2
            } else if entry.search_lower.contains(&needle) {
                3
            } else {
                continue;
            };
            ranked.push((other, rank, Reverse(date), index));
        }
        ranked.sort_unstable();
        // Extract excerpts only for the short list the user can actually see.
        let limit = if recent { RECENT_LIMIT } else { LOCAL_LIMIT };
        for (other, rank, _, board_index) in ranked {
            if other {
                if self.results.len() - self.near == OTHER_LIMIT {
                    break;
                }
            } else if self.near == limit {
                continue;
            } else {
                self.near += 1;
            }
            let board = &self.boards[board_index];
            let title_match = if !recent && rank < 2 {
                find_case_insensitive(&board.title, &query.path)
            } else {
                None
            };
            let snippet = if rank >= 2 && self.index[board_index].search_lower.contains(&needle) {
                extract_snippet(&board.search_text, &query.path)
            } else {
                None
            };
            self.results.push(GalleryMatch {
                board_index,
                title_match,
                snippet,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(id: &str, path: Option<&str>, date: i64) -> SavedBoardSummary {
        SavedBoardSummary::new(id, id, path.map(Into::into), "same", date, None, "", None)
    }

    fn search<'a>(boards: &'a mut BoardSearch, root: Option<&str>, raw: &str) -> Vec<&'a str> {
        boards.update(root.map(Path::new), raw, &FileQuery::parse(raw));
        (0..boards.results.len())
            .map(|i| boards.get(i).unwrap().0.id.as_str())
            .collect()
    }

    #[test]
    fn groups_by_full_path_even_when_projects_have_the_same_name() {
        let mut boards = BoardSearch::new(vec![
            board("Plan", Some("two/same"), 3),
            board("First plan", Some("one/same"), 2),
            board("Plan shared", None, 1),
        ]);
        assert_eq!(
            search(&mut boards, Some("one/same"), " PLAN "),
            ["Plan shared", "First plan", "Plan"]
        );
        assert_eq!(boards.counts(), (2, 1));
        assert_eq!(
            search(&mut boards, None, "plan"),
            ["Plan shared", "Plan", "First plan"]
        );
        assert_eq!(boards.counts(), (1, 2));
        assert_eq!(search(&mut boards, None, ""), ["Plan shared"]);
        assert_eq!(boards.counts(), (1, 0));
        assert!(search(&mut boards, None, "missing").is_empty());
        assert_eq!(boards.counts(), (0, 0));
    }

    #[test]
    fn ranks_titles_before_metadata_and_content_with_unicode_highlights() {
        let mut body = board("Body", None, 8);
        body.search_text = "сводка 📈 ВЫРУЧКА за месяц".into();
        let mut boards = BoardSearch::new(vec![
            body,
            board("Chat", None, 7).with_chat_title("выручка"),
            board("📈 Выручка", None, 6),
            board("Выручка за год", None, 1),
            board("Выручка за май", None, 2),
        ]);
        assert_eq!(
            search(&mut boards, None, "выруч"),
            [
                "Выручка за май",
                "Выручка за год",
                "📈 Выручка",
                "Chat",
                "Body"
            ]
        );
        let (board, hit) = boards.get(2).unwrap();
        assert_eq!(
            board.title.get(hit.title_match.clone().unwrap()),
            Some("Выруч")
        );
        let snippet = boards.get(4).unwrap().1.snippet.as_ref().unwrap();
        assert_eq!(snippet.text.get(snippet.match_range.clone()), Some("ВЫРУЧ"));
    }

    #[test]
    fn recent_uses_open_time_and_limits_are_independent() {
        let mut boards = BoardSearch::new(
            (0..30)
                .map(|i| {
                    let path = (i >= 15).then_some("other");
                    board(&format!("result-{i}"), path, i).with_opened_at(100 - i)
                })
                .collect(),
        );
        assert_eq!(
            search(&mut boards, None, "  "),
            ["result-0", "result-1", "result-2", "result-3"]
        );
        let ids = search(&mut boards, None, "result");
        assert_eq!(ids.len(), 12);
        assert_eq!(ids[0], "result-14");
        assert_eq!(ids[7], "result-29");
        assert_eq!(boards.counts(), (7, 5));
    }

    #[test]
    fn location_syntax_never_selects_a_board() {
        let mut boards = BoardSearch::new(vec![board("main.rs: notes", None, 0)]);
        assert_eq!(
            search(&mut boards, None, "main.rs: notes"),
            ["main.rs: notes"]
        );
        for raw in ["main.rs:", "main.rs:4", "main.rs:12:3", ":2:1"] {
            assert!(search(&mut boards, None, raw).is_empty());
        }
    }
}
