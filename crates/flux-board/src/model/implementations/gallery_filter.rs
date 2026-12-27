//! Filtering, full-text search inside board contents, UTF-8-safe highlight extraction, and sorting.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use crate::api::gallery::{GallerySort, GalleryViewMode, ListColumn, SavedBoardSummary};
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;
use crate::model::implementations::gallery_dates::matches_when;
use crate::model::structs::gallery_filters::GalleryFilters;
use crate::model::structs::gallery_match::GalleryMatch;
use crate::model::structs::gallery_project_option::GalleryProjectOption;
use crate::model::structs::gallery_search_entry::GallerySearchEntry;
use crate::model::structs::gallery_snippet::GallerySnippet;

/// Characters of context before and after the matched substring in a board body snippet.
const SNIPPET_BEFORE_CHARS: usize = 20;
const SNIPPET_AFTER_CHARS: usize = 26;

/// Precomputes lowercase search fields for `boards` once when the list changes.
pub fn build_search_index(boards: &[SavedBoardSummary]) -> Vec<GallerySearchEntry> {
    boards.iter().map(build_search_entry).collect()
}

/// Precomputes lowercase search fields for a single board.
pub fn build_search_entry(board: &SavedBoardSummary) -> GallerySearchEntry {
    let mut meta = String::new();
    meta.push_str(&board.category.label().to_lowercase());
    meta.push('\0');
    meta.push_str(&board.project_name.to_lowercase());
    if let Some(chat) = board.chat_title.as_deref() {
        meta.push('\0');
        meta.push_str(&chat.to_lowercase());
    }
    if let Some(agent) = board.resolved_agent_name() {
        meta.push('\0');
        meta.push_str(&agent.to_lowercase());
    }
    GallerySearchEntry {
        title_lower: board.title.to_lowercase(),
        search_lower: board.search_text.to_lowercase(),
        meta_lower: meta,
    }
}

/// Filters and sorts `boards` for the active view mode (`Wall` or `List`).
pub fn filter_and_sort(
    boards: &[SavedBoardSummary],
    filters: &GalleryFilters,
    mode: GalleryViewMode,
    now_unix: i64,
) -> Vec<GalleryMatch> {
    let index = build_search_index(boards);
    filter_and_sort_indexed(boards, &index, filters, mode, now_unix)
}

/// Filters and sorts `boards` using a pre-folded search `index` (avoids re-lowercasing per keystroke).
pub fn filter_and_sort_indexed(
    boards: &[SavedBoardSummary],
    index: &[GallerySearchEntry],
    filters: &GalleryFilters,
    mode: GalleryViewMode,
    now_unix: i64,
) -> Vec<GalleryMatch> {
    let query = filters.query.trim();
    let query_lower = if query.is_empty() {
        String::new()
    } else {
        query.to_lowercase()
    };
    let mut matches: Vec<GalleryMatch> = boards
        .iter()
        .enumerate()
        .filter_map(|(board_index, board)| {
            if !matches_filters(board, filters, now_unix) {
                return None;
            }
            if query.is_empty() {
                return Some(GalleryMatch {
                    board_index,
                    title_match: None,
                    snippet: None,
                });
            }
            match_query(
                board,
                index.get(board_index),
                board_index,
                query,
                &query_lower,
            )
        })
        .collect();

    matches.sort_by(|a, b| {
        compare_boards(
            &boards[a.board_index],
            &boards[b.board_index],
            filters,
            mode,
        )
    });
    matches
}

fn matches_filters(board: &SavedBoardSummary, filters: &GalleryFilters, now_unix: i64) -> bool {
    match &filters.project {
        GalleryProjectFilter::All => {}
        GalleryProjectFilter::Shared => {
            if !board.is_shared() {
                return false;
            }
        }
        GalleryProjectFilter::Project { path, name } => {
            if !board.is_shared() {
                if let Some(filter_path) = path {
                    if board.project_path.as_ref() != Some(filter_path) {
                        return false;
                    }
                } else if board.project_name != *name {
                    return false;
                }
            }
        }
    }
    if let Some(category) = filters.category
        && board.category != category
    {
        return false;
    }
    if let Some(agent_id) = filters.agent_id.as_deref()
        && board.agent_id.as_deref() != Some(agent_id)
    {
        return false;
    }
    if let Some(when) = filters.when
        && !matches_when(board.saved_at_unix, when, now_unix)
    {
        return false;
    }
    true
}

fn match_query(
    board: &SavedBoardSummary,
    entry: Option<&GallerySearchEntry>,
    board_index: usize,
    query: &str,
    query_lower: &str,
) -> Option<GalleryMatch> {
    let (title_hit, body_hit, meta_hit) = if let Some(folded) = entry {
        (
            folded.title_lower.contains(query_lower),
            folded.search_lower.contains(query_lower),
            folded.meta_lower.contains(query_lower),
        )
    } else {
        (true, true, true)
    };
    if !title_hit && !body_hit && !meta_hit {
        return None;
    }
    let title_match = if title_hit {
        find_case_insensitive(&board.title, query)
    } else {
        None
    };
    let has_meta = title_match.is_some()
        || (meta_hit
            && (find_case_insensitive(board.category.label(), query).is_some()
                || find_case_insensitive(&board.project_name, query).is_some()
                || board
                    .chat_title
                    .as_deref()
                    .is_some_and(|chat| find_case_insensitive(chat, query).is_some())
                || board
                    .resolved_agent_name()
                    .is_some_and(|agent| find_case_insensitive(agent, query).is_some())));
    let body_snippet = if body_hit && title_match.is_none() {
        extract_snippet(&board.search_text, query)
    } else {
        None
    };
    if !has_meta && !body_hit {
        return None;
    }
    if !has_meta && body_snippet.is_none() {
        return None;
    }
    Some(GalleryMatch {
        board_index,
        title_match,
        snippet: body_snippet,
    })
}

fn compare_boards(
    a: &SavedBoardSummary,
    b: &SavedBoardSummary,
    filters: &GalleryFilters,
    mode: GalleryViewMode,
) -> Ordering {
    let ord = match mode {
        GalleryViewMode::List => {
            let base = compare_column(a, b, filters.list_column);
            if filters.list_ascending {
                base
            } else {
                base.reverse()
            }
        }
        GalleryViewMode::Wall => match filters.sort {
            GallerySort::Newest => b.saved_at_unix.cmp(&a.saved_at_unix),
            GallerySort::LeastRecentlyOpened => {
                a.effective_opened_at().cmp(&b.effective_opened_at())
            }
            GallerySort::Title => cmp_ci(&a.title, &b.title),
        },
    };
    ord.then_with(|| a.id.cmp(&b.id))
}

fn compare_column(a: &SavedBoardSummary, b: &SavedBoardSummary, column: ListColumn) -> Ordering {
    match column {
        ListColumn::Title => cmp_ci(&a.title, &b.title),
        ListColumn::Category => cmp_ci(a.category.label(), b.category.label()),
        ListColumn::Project => cmp_ci(&a.project_name, &b.project_name),
        ListColumn::Agent => cmp_ci(
            a.resolved_agent_name().unwrap_or(""),
            b.resolved_agent_name().unwrap_or(""),
        ),
        ListColumn::SavedAt => a.saved_at_unix.cmp(&b.saved_at_unix),
        ListColumn::DataAt => a.data_at_unix.cmp(&b.data_at_unix),
        ListColumn::OpenedAt => a.effective_opened_at().cmp(&b.effective_opened_at()),
    }
}

fn cmp_ci(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

/// Finds the first Unicode case-insensitive occurrence of `needle` inside `haystack` and returns
/// a guaranteed-valid UTF-8 byte range in `haystack`.
pub fn find_case_insensitive(haystack: &str, needle: &str) -> Option<Range<usize>> {
    let needle_chars: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    if needle_chars.is_empty() {
        return None;
    }
    // Map every lowercased char back to its originating byte span in `haystack`.
    let mut folded: Vec<(char, usize, usize)> = Vec::with_capacity(haystack.len());
    for (byte_start, ch) in haystack.char_indices() {
        let byte_end = byte_start + ch.len_utf8();
        for lower in ch.to_lowercase() {
            folded.push((lower, byte_start, byte_end));
        }
    }
    if needle_chars.len() > folded.len() {
        return None;
    }
    for start in 0..=folded.len() - needle_chars.len() {
        if folded[start..start + needle_chars.len()]
            .iter()
            .zip(needle_chars.iter())
            .all(|((ch, _, _), want)| ch == want)
        {
            let byte_start = folded[start].1;
            let byte_end = folded[start + needle_chars.len() - 1].2;
            return Some(byte_start..byte_end);
        }
    }
    None
}

/// Extracts a trimmed context snippet around the first match of `query` in `text`, safe for any
/// UTF-8 (Cyrillic, emoji, multi-byte scripts).
pub fn extract_snippet(text: &str, query: &str) -> Option<GallerySnippet> {
    let hit = find_case_insensitive(text, query)?;
    let char_offsets: Vec<usize> = text.char_indices().map(|(idx, _)| idx).collect();
    let total_chars = char_offsets.len();
    let hit_start_char = char_offsets.partition_point(|&b| b < hit.start);
    let hit_end_char = char_offsets.partition_point(|&b| b < hit.end);

    let win_start_char = hit_start_char.saturating_sub(SNIPPET_BEFORE_CHARS);
    let win_end_char = (hit_end_char + SNIPPET_AFTER_CHARS).min(total_chars);

    let win_start_byte = char_offsets.get(win_start_char).copied().unwrap_or(0);
    let win_end_byte = char_offsets
        .get(win_end_char)
        .copied()
        .unwrap_or(text.len());

    let raw_slice = &text[win_start_byte..win_end_byte];
    let trimmed_leading = raw_slice.len() - raw_slice.trim_start().len();
    let trimmed = raw_slice.trim();
    let rel_start = hit.start.saturating_sub(win_start_byte + trimmed_leading);
    let rel_end = (hit.end.saturating_sub(win_start_byte + trimmed_leading)).min(trimmed.len());

    Some(GallerySnippet {
        prefix_ellipsis: win_start_char > 0,
        text: trimmed.to_string(),
        match_range: rel_start..rel_end,
        suffix_ellipsis: win_end_char < total_chars,
    })
}

/// Unique projects present in `boards`, preserving first-seen order and distinguishing same-named
/// projects located at different paths.
pub fn unique_projects(boards: &[SavedBoardSummary]) -> Vec<GalleryProjectOption> {
    let mut raw: Vec<(Option<std::path::PathBuf>, String)> = Vec::new();
    for board in boards {
        let Some(path) = board.project_path.as_ref() else {
            continue;
        };
        let name = if !board.project_name.is_empty() {
            board.project_name.clone()
        } else {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        if name.is_empty() {
            continue;
        }
        if !raw
            .iter()
            .any(|(existing, _)| existing.as_ref() == Some(path))
        {
            raw.push((Some(path.clone()), name));
        }
    }
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for (_, name) in &raw {
        *name_counts.entry(name.clone()).or_insert(0) += 1;
    }
    raw.into_iter()
        .map(|(path, name)| {
            let duplicated = name_counts.get(&name).copied().unwrap_or(0) > 1;
            let label = if duplicated {
                disambiguated_project_label(&name, path.as_deref())
            } else {
                name.clone()
            };
            GalleryProjectOption { path, name, label }
        })
        .collect()
}

fn disambiguated_project_label(name: &str, path: Option<&Path>) -> String {
    let Some(path) = path else {
        return name.to_string();
    };
    if let Some(parent) = path.parent().and_then(|p| p.file_name()) {
        format!("{name} ({})", parent.to_string_lossy())
    } else {
        format!("{name} ({})", path.display())
    }
}

/// Unique `(agent_id, display_name)` pairs present in `boards`, preserving first-seen order.
pub fn unique_agents(boards: &[SavedBoardSummary]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for board in boards {
        let Some(id) = board.agent_id.as_deref().filter(|s| !s.is_empty()) else {
            continue;
        };
        if out.iter().any(|(existing, _)| existing == id) {
            continue;
        }
        let name = board.resolved_agent_name().unwrap_or(id).to_string();
        out.push((id.to_string(), name));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::api::gallery::BoardCategory;

    fn sample(
        id: &str,
        title: &str,
        project: Option<&str>,
        saved: i64,
        text: &str,
    ) -> SavedBoardSummary {
        SavedBoardSummary::new(
            id,
            title,
            project.map(|p| PathBuf::from(format!("/work/{p}"))),
            project.unwrap_or("flux"),
            saved,
            None,
            text,
            None,
        )
    }

    #[test]
    fn unicode_cyrillic_and_emoji_search_and_snippet_never_panic() {
        let text = "Итог ноября 🚀 4,52 млн ₽ (+6,9 % к октябрю), Анна Каренина, Обломов.";
        let hit = find_case_insensitive(text, "каренина").unwrap();
        assert_eq!(&text[hit], "Каренина");

        let snippet = extract_snippet(text, "обломов").unwrap();
        assert!(snippet.prefix_ellipsis);
        assert_eq!(&snippet.text[snippet.match_range], "Обломов");
    }

    #[test]
    fn project_filter_includes_shared_boards_and_shared_filter_isolates_them() {
        let boards = vec![
            sample("a", "Alpha", Some("flux"), 100, ""),
            sample("b", "Beta", Some("polka"), 200, ""),
            sample("c", "Shared", None, 300, ""),
        ];
        let mut filters = GalleryFilters {
            project: GalleryProjectFilter::Project {
                path: Some(PathBuf::from("/work/polka")),
                name: "polka".into(),
            },
            ..Default::default()
        };
        let ids: Vec<&str> = filter_and_sort(&boards, &filters, GalleryViewMode::Wall, 300)
            .iter()
            .map(|m| boards[m.board_index].id.as_str())
            .collect();
        assert_eq!(ids, ["c", "b"]);

        filters.project = GalleryProjectFilter::Shared;
        let ids: Vec<&str> = filter_and_sort(&boards, &filters, GalleryViewMode::Wall, 300)
            .iter()
            .map(|m| boards[m.board_index].id.as_str())
            .collect();
        assert_eq!(ids, ["c"]);
    }

    #[test]
    fn content_search_matches_inside_board_text_and_produces_snippet() {
        let boards = vec![
            sample(
                "a",
                "Выручка за ноябрь",
                Some("polka"),
                100,
                "Анна Каренина и Обломов",
            ),
            sample("b", "План 0.11.0", Some("flux"), 200, "Четыре беты"),
        ];
        let filters = GalleryFilters {
            query: "каренин".into(),
            ..Default::default()
        };
        let results = filter_and_sort(&boards, &filters, GalleryViewMode::Wall, 200);
        assert_eq!(results.len(), 1);
        assert_eq!(boards[results[0].board_index].id, "a");
        assert!(results[0].title_match.is_none());
        let snip = results[0].snippet.as_ref().expect("body snippet");
        assert_eq!(&snip.text[snip.match_range.clone()], "Каренин");
    }

    #[test]
    fn sort_modes_and_list_columns_order_correctly() {
        let boards = vec![
            sample("a", "Zeta", Some("flux"), 300, "")
                .with_category(BoardCategory::Dashboard)
                .with_opened_at(500),
            sample("b", "Alpha", Some("polka"), 100, "")
                .with_category(BoardCategory::Video)
                .with_opened_at(100),
        ];
        let mut filters = GalleryFilters {
            sort: GallerySort::LeastRecentlyOpened,
            ..Default::default()
        };
        let stale = filter_and_sort(&boards, &filters, GalleryViewMode::Wall, 600);
        assert_eq!(boards[stale[0].board_index].id, "b");

        filters.sort = GallerySort::Title;
        let by_title = filter_and_sort(&boards, &filters, GalleryViewMode::Wall, 600);
        assert_eq!(boards[by_title[0].board_index].id, "b");

        filters.toggle_list_column(ListColumn::Title);
        assert!(filters.list_ascending);
        let list_asc = filter_and_sort(&boards, &filters, GalleryViewMode::List, 600);
        assert_eq!(boards[list_asc[0].board_index].id, "b");
        filters.toggle_list_column(ListColumn::Title);
        assert!(!filters.list_ascending);
        let list_desc = filter_and_sort(&boards, &filters, GalleryViewMode::List, 600);
        assert_eq!(boards[list_desc[0].board_index].id, "a");
    }

    #[test]
    fn same_named_projects_at_different_paths_stay_distinct() {
        let boards = vec![
            SavedBoardSummary::new(
                "work-app",
                "Work App",
                Some(PathBuf::from("/work/app")),
                "app",
                300,
                None,
                "",
                None,
            ),
            SavedBoardSummary::new(
                "personal-app",
                "Personal App",
                Some(PathBuf::from("/personal/app")),
                "app",
                200,
                None,
                "",
                None,
            ),
            sample("shared", "Shared", None, 100, ""),
        ];
        let options = unique_projects(&boards);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].label, "app (work)");
        assert_eq!(options[1].label, "app (personal)");

        let filters = GalleryFilters {
            project: GalleryProjectFilter::Project {
                path: Some(PathBuf::from("/work/app")),
                name: "app".into(),
            },
            ..Default::default()
        };
        let ids: Vec<&str> = filter_and_sort(&boards, &filters, GalleryViewMode::Wall, 300)
            .iter()
            .map(|m| boards[m.board_index].id.as_str())
            .collect();
        assert_eq!(ids, ["work-app", "shared"]);
    }

    #[test]
    fn indexed_search_handles_spaces_and_slashes_consistently() {
        let boards = vec![
            sample("plan", "План беты 0.11.0", Some("flux"), 300, "Четыре беты"),
            sample(
                "orders",
                "Разбор /orders",
                Some("polka"),
                200,
                "Медленный запрос /orders",
            ),
        ];
        let index = build_search_index(&boards);

        let filters_space = GalleryFilters {
            query: "план беты".into(),
            ..Default::default()
        };
        let res_space =
            filter_and_sort_indexed(&boards, &index, &filters_space, GalleryViewMode::Wall, 300);
        assert_eq!(res_space.len(), 1);
        assert_eq!(boards[res_space[0].board_index].id, "plan");

        let filters_slash = GalleryFilters {
            query: "/orders".into(),
            ..Default::default()
        };
        let res_slash =
            filter_and_sort_indexed(&boards, &index, &filters_slash, GalleryViewMode::Wall, 300);
        assert_eq!(res_slash.len(), 1);
        assert_eq!(boards[res_slash[0].board_index].id, "orders");
    }
}
