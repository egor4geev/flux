use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use flux_plugin::api::ui::{Look, TreeSpec};
use gpui::{ListAlignment, ListOffset, ListState, ScrollStrategy, UniformListScrollHandle, px};

use crate::base::motion::{self, Disclosure};
use crate::model::view::{
    Arrival, ROW_HEIGHT, TWO_LINE_HEIGHT, TreeMove, TreeState, Visible, card_height,
};

/// The rows that came with one view come one after another, this far apart, at most
/// [`ARRIVAL_CAP`] rows' worth — as the rows of an opened folder unfold.
const ARRIVAL_STEP: Duration = Duration::from_millis(16);

const ARRIVAL_CAP: usize = 12;

/// A list of rows of their own heights measures them this far past its edges.
const LIST_OVERDRAW: f32 = 300.;

impl TreeState {
    pub(in crate::model::view) fn new() -> Self {
        Self {
            rows: Vec::new(),
            children: Vec::new(),
            roots: Vec::new(),
            parents: Vec::new(),
            visible: Vec::new(),
            expanded: HashMap::new(),
            disclosure: Disclosure::default(),
            arrivals: HashMap::new(),
            column: 0,
            selected: None,
            scroll: UniformListScrollHandle::new(),
            list: ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW)),
            wrapped: false,
            headings: false,
            cards: false,
            two_line: false,
            has_tags: false,
            has_actions: false,
            has_pictures: false,
        }
    }

    /// The height of a drawn row: a list row's, or a card's with its gap.
    pub(crate) fn row_height(&self) -> f32 {
        if self.cards {
            card_height(self.has_tags, self.has_actions)
        } else if self.two_line {
            TWO_LINE_HEIGHT
        } else {
            ROW_HEIGHT
        }
    }

    /// The plugin's new rows. A parent must come before its children; a row pointing elsewhere
    /// goes to the top level.
    pub(in crate::model::view) fn update(&mut self, spec: TreeSpec, look: Option<Look>) {
        self.wrapped = look == Some(Look::Wrapped);
        self.headings = matches!(look, Some(Look::Headings | Look::Wrapped)) && !spec.cards;
        let top = self.top_row();
        self.cards = spec.cards;
        self.two_line = spec.two_line && !spec.cards;
        self.rows = spec.rows;
        self.has_tags = self.rows.iter().any(|row| !row.tags.is_empty());
        self.has_actions = self.rows.iter().any(|row| !row.actions.is_empty());
        self.has_pictures = self
            .rows
            .iter()
            .any(|row| row.avatar.is_some() || row.icon.is_some());
        self.children = vec![Vec::new(); self.rows.len()];
        self.roots.clear();
        self.parents = vec![None; self.rows.len()];
        for (index, row) in self.rows.iter().enumerate() {
            match row.parent.map(|parent| parent as usize) {
                Some(parent) if parent < index => {
                    self.children[parent].push(index);
                    self.parents[index] = Some(parent);
                }
                _ => self.roots.push(index),
            }
        }
        let keys: HashSet<&str> = self.rows.iter().map(|row| row.key.as_str()).collect();
        self.expanded.retain(|key, _| keys.contains(key.as_str()));
        self.arrivals
            .retain(|key, arrival| keys.contains(key.as_str()) && arrival.running());
        for row in &self.rows {
            self.expanded.entry(row.key.clone()).or_insert(row.expanded);
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|key| !keys.contains(key.as_str()))
        {
            self.selected = None;
        }
        self.recompute();
        self.keep_top_row(top);
    }

    /// A top row over its children that is their heading: small letters, always open, not to be
    /// chosen. One with an icon stays a row — a file over its places.
    pub(crate) fn is_heading(&self, row: usize) -> bool {
        self.headings
            && self.parents[row].is_none()
            && !self.children[row].is_empty()
            && self.rows[row].icon.is_none()
    }

    /// How many rows are under it.
    pub(crate) fn children_count(&self, row: usize) -> usize {
        self.children[row].len()
    }

    /// The drawn row nearest to `index` that can be chosen: farther on in the direction of the
    /// movement, else back.
    pub(crate) fn selectable(&self, index: usize, forward: bool) -> Option<usize> {
        let can = |at: &usize| !self.is_heading(self.visible[*at].row);
        let index = index.min(self.visible.len().checked_sub(1)?);
        let on = (index..self.visible.len()).find(can);
        let back = (0..=index).rev().find(can);
        match forward {
            true => on.or(back),
            false => back.or(on),
        }
    }

    /// Scrolls the drawn row at `index` into view.
    pub(crate) fn reveal(&self, index: usize, strategy: ScrollStrategy) {
        match self.wrapped {
            // A heading over the first row comes with it.
            true if index == 1 && self.is_heading(self.visible[0].row) => {
                self.list.scroll_to_reveal_item(0);
                self.list.scroll_to_reveal_item(1);
            }
            true => self.list.scroll_to_reveal_item(index),
            false => self.scroll.scroll_to_item(index, strategy),
        }
    }

    /// The row at the list's top and how far it is scrolled: the place to come back to when the
    /// rows change.
    fn top_row(&self) -> Option<(String, ListOffset)> {
        let top = self.list.logical_scroll_top();
        let row = self.visible.get(top.item_ix)?.row;
        Some((self.rows[row].key.clone(), top))
    }

    /// The rows changed: their heights are measured anew, the row that was at the top stays there.
    fn keep_top_row(&self, top: Option<(String, ListOffset)>) {
        self.list.reset(self.visible.len());
        let Some((key, offset)) = top else {
            return;
        };
        let now = self
            .visible
            .iter()
            .position(|visible| self.rows[visible.row].key == key);
        self.list.scroll_to(ListOffset {
            item_ix: now.unwrap_or(offset.item_ix),
            ..offset
        });
    }

    pub(crate) fn is_expanded(&self, row: usize) -> bool {
        if self.is_heading(row) {
            return true;
        }
        self.expanded
            .get(&self.rows[row].key)
            .copied()
            .unwrap_or(self.rows[row].expanded)
    }

    /// The drawn rows, after the expansion changed.
    fn recompute(&mut self) {
        let mut visible = Vec::with_capacity(self.rows.len());
        let mut stack: Vec<(usize, usize)> = self.roots.iter().rev().map(|&row| (row, 0)).collect();
        while let Some((row, depth)) = stack.pop() {
            let has_children = !self.children[row].is_empty();
            visible.push(Visible {
                row,
                depth,
                has_children,
            });
            if has_children && self.is_expanded(row) {
                stack.extend(
                    self.children[row]
                        .iter()
                        .rev()
                        .map(|&child| (child, depth + 1)),
                );
            }
        }
        self.visible = visible;
        // A selected row hidden inside a collapsed parent: the nearest visible ancestor.
        if let Some(key) = &self.selected
            && !self.visible.iter().any(|v| &self.rows[v.row].key == key)
        {
            let mut row = self.rows.iter().position(|r| &r.key == key);
            while let Some(index) = row {
                if self.visible.iter().any(|v| v.row == index) {
                    break;
                }
                row = self.parents[index];
            }
            self.selected = row.map(|index| self.rows[index].key.clone());
        }
        self.disclosure_rows();
    }

    /// Tells the disclosure where the rows under each expanded row are drawn now: the deeper ones
    /// right after it (none yet when the plugin hasn't sent its children).
    fn disclosure_rows(&mut self) {
        let (rows, visible, expanded) = (&self.rows, &self.visible, &self.expanded);
        self.disclosure.rows_changed(|key| {
            let index = visible.iter().position(|v| rows[v.row].key == *key)?;
            let node = visible[index];
            if !expanded
                .get(key)
                .copied()
                .unwrap_or(rows[node.row].expanded)
            {
                return None;
            }
            let end = visible[index + 1..]
                .iter()
                .position(|v| v.depth <= node.depth)
                .map_or(visible.len(), |offset| index + 1 + offset);
            Some(index + 1..end)
        });
    }

    /// Rows came with the view ([`came_in`](crate::model::view::came_in): their keys and sides) — after [`TreeState::update`]:
    /// they unfold or slide in from `now`, one after another.
    pub(in crate::model::view) fn arrive(&mut self, came: Vec<(String, f32)>, now: Instant) {
        for (index, (key, side)) in came.into_iter().enumerate() {
            let since = now + motion::stagger(index, ARRIVAL_STEP, ARRIVAL_CAP);
            self.arrivals.insert(key, Arrival { since, side });
        }
    }

    /// Forgets the rows that have come and settled.
    pub(crate) fn settle(&mut self) {
        if !self.arrivals.is_empty() {
            self.arrivals.retain(|_, arrival| arrival.running());
        }
    }

    /// The user (a click, a key) expanded or collapsed the row `key` — after
    /// [`TreeState::toggle`]: its chevron turns, the rows it shows unfold. What the plugin expands
    /// (`tree-row.expanded`) simply shows.
    pub(crate) fn user_toggled(&mut self, key: String, expanded: bool) {
        self.disclosure.toggled(key, expanded);
        self.disclosure_rows();
    }

    /// The selected row's index among the drawn ones.
    pub(crate) fn selected_index(&self) -> Option<usize> {
        let key = self.selected.as_ref()?;
        self.visible
            .iter()
            .position(|v| &self.rows[v.row].key == key)
    }

    /// Selects the drawn row at `index`; returns its key if the selection changed.
    pub(crate) fn select(&mut self, index: usize) -> Option<String> {
        let key = self.rows[self.visible.get(index)?.row].key.clone();
        if self.selected.as_ref() == Some(&key) {
            return None;
        }
        self.selected = Some(key.clone());
        Some(key)
    }

    /// Expands or collapses a row; returns whether it is expanded now.
    pub(crate) fn toggle(&mut self, row: usize) -> bool {
        let expanded = !self.is_expanded(row);
        self.expanded.insert(self.rows[row].key.clone(), expanded);
        let top = self.top_row();
        self.recompute();
        self.keep_top_row(top);
        expanded
    }

    /// →: a collapsed row with children expands; an expanded one hands the selection to its
    /// first child.
    pub(crate) fn expand_selected(&mut self) -> TreeMove {
        let Some(index) = self.selected_index() else {
            return TreeMove::None;
        };
        let visible = self.visible[index];
        if !visible.has_children {
            return TreeMove::None;
        }
        if !self.is_expanded(visible.row) {
            let key = self.rows[visible.row].key.clone();
            return TreeMove::Toggled(key, self.toggle(visible.row));
        }
        match self.select(index + 1) {
            Some(key) => TreeMove::Selected(index + 1, key),
            None => TreeMove::None,
        }
    }

    /// ←: an expanded row collapses; otherwise the selection goes to the parent.
    pub(crate) fn collapse_selected(&mut self) -> TreeMove {
        let Some(index) = self.selected_index() else {
            return TreeMove::None;
        };
        let visible = self.visible[index];
        if visible.has_children && self.is_expanded(visible.row) {
            let key = self.rows[visible.row].key.clone();
            return TreeMove::Toggled(key, self.toggle(visible.row));
        }
        let Some(parent) = self.parents[visible.row] else {
            return TreeMove::None;
        };
        let Some(at) = self.visible.iter().position(|v| v.row == parent) else {
            return TreeMove::None;
        };
        if self.is_heading(parent) {
            return TreeMove::None;
        }
        match self.select(at) {
            Some(key) => TreeMove::Selected(at, key),
            None => TreeMove::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::view::{Styles, another_screen, came_in, holds_cards, holds_tree};
    use flux_plugin::api::ui::{BadgeSpec, Element, ElementKind, Span, Tone, TreeRow, View};

    fn row(key: &str, parent: Option<u32>, expanded: bool) -> TreeRow {
        TreeRow {
            key: key.to_string(),
            parent,
            icon: None,
            label: vec![Span {
                text: key.to_string(),
                tone: Tone::Normal,
                bold: false,
                code: false,
                highlight: false,
            }],
            detail: None,
            badge: None,
            expanded,
            subtitle: None,
            tags: Vec::new(),
            actions: Vec::new(),
            avatar: None,
            badge_tone: None,
            label_icons: Vec::new(),
            mention: false,
        }
    }

    /// Two files with two items each; the first file expanded.
    fn spec() -> TreeSpec {
        TreeSpec {
            rows: vec![
                row("a.rs", None, true),
                row("a.rs:1", Some(0), false),
                row("a.rs:2", Some(0), false),
                row("b.rs", None, false),
                row("b.rs:7", Some(3), false),
            ],
            empty_text: None,
            cards: false,
            two_line: false,
        }
    }

    #[test]
    fn tree_sync_moves_rows_and_tracks_columns() {
        use crate::model::view::{card_columns, sync_tree};

        let mut trees = HashMap::new();
        let mut cards = spec();
        cards.cards = true;
        sync_tree(
            &mut trees,
            "lane",
            &mut cards,
            None,
            true,
            &HashMap::new(),
            2,
            Instant::now(),
        );
        assert!(cards.rows.is_empty());
        assert!(cards.cards);
        assert!(trees["lane"].arrivals.is_empty());
        assert_eq!(card_columns(&trees)["a.rs"], 2);
    }

    fn keys(tree: &TreeState) -> Vec<&str> {
        tree.visible
            .iter()
            .map(|v| tree.rows[v.row].key.as_str())
            .collect()
    }

    #[test]
    fn rows_under_collapsed_parents_are_hidden() {
        let mut tree = TreeState::new();
        tree.update(spec(), None);
        assert_eq!(keys(&tree), ["a.rs", "a.rs:1", "a.rs:2", "b.rs"]);
        assert_eq!(tree.visible[1].depth, 1);
        assert!(tree.visible[0].has_children && !tree.visible[1].has_children);
    }

    #[test]
    fn the_users_expansion_wins_over_the_plugins() {
        let mut tree = TreeState::new();
        tree.update(spec(), None);
        assert!(!tree.toggle(0));
        assert!(tree.toggle(3));
        // The plugin sends the same rows again, with its own idea of what is expanded.
        tree.update(spec(), None);
        assert_eq!(keys(&tree), ["a.rs", "b.rs", "b.rs:7"]);
        // A key gone and back is new again: the plugin's choice.
        let mut without_b = spec();
        without_b.rows.truncate(3);
        tree.update(without_b, None);
        tree.update(spec(), None);
        assert_eq!(keys(&tree), ["a.rs", "b.rs"]);
    }

    #[test]
    fn headings_stay_open_and_are_passed_over() {
        let mut tree = TreeState::new();
        tree.update(spec(), Some(Look::Wrapped));
        // Both files have places: their rows are there though the second came collapsed.
        assert_eq!(keys(&tree), ["a.rs", "a.rs:1", "a.rs:2", "b.rs", "b.rs:7"]);
        assert!(tree.is_heading(0) && !tree.is_heading(1));
        assert_eq!(tree.children_count(0), 2);
        assert_eq!(tree.selectable(0, true), Some(1));
        assert_eq!(tree.selectable(3, true), Some(4));
        assert_eq!(tree.selectable(3, false), Some(2));
        // Nothing over the first row to choose: it stays chosen.
        assert_eq!(tree.selectable(0, false), Some(1));
        tree.select(1);
        assert_eq!(tree.collapse_selected(), TreeMove::None);
        assert_eq!(tree.list.item_count(), 5);

        // A file with an icon is a row: it closes and can be chosen.
        let mut files = spec();
        files.rows[0].icon = Some("file".to_string());
        files.rows[3].icon = Some("file".to_string());
        tree.update(files, Some(Look::Wrapped));
        assert!(!tree.is_heading(0));
        assert_eq!(keys(&tree), ["a.rs", "a.rs:1", "a.rs:2", "b.rs"]);
        // Cards have no headings.
        let mut cards = spec();
        cards.cards = true;
        tree.update(cards, Some(Look::Wrapped));
        assert!(!tree.is_heading(0));
    }

    #[test]
    fn keys_move_the_selection_and_expand() {
        let mut tree = TreeState::new();
        tree.update(spec(), None);
        assert_eq!(tree.select(3), Some("b.rs".to_string()));
        assert_eq!(tree.select(3), None);
        assert_eq!(
            tree.expand_selected(),
            TreeMove::Toggled("b.rs".to_string(), true)
        );
        assert_eq!(
            tree.expand_selected(),
            TreeMove::Selected(4, "b.rs:7".to_string())
        );
        assert_eq!(tree.expand_selected(), TreeMove::None);
        assert_eq!(
            tree.collapse_selected(),
            TreeMove::Selected(3, "b.rs".to_string())
        );
        assert_eq!(
            tree.collapse_selected(),
            TreeMove::Toggled("b.rs".to_string(), false)
        );
        assert_eq!(tree.collapse_selected(), TreeMove::None);
    }

    #[test]
    fn a_hidden_selection_goes_to_the_visible_parent() {
        let mut tree = TreeState::new();
        tree.update(spec(), None);
        tree.select(2);
        tree.toggle(0);
        assert_eq!(tree.selected.as_deref(), Some("a.rs"));
        // A selected row the plugin no longer sends is no longer selected.
        tree.select(1);
        tree.update(
            TreeSpec {
                rows: vec![row("c.rs", None, false)],
                empty_text: None,
                cards: false,
                two_line: false,
            },
            None,
        );
        assert_eq!(tree.selected, None);
    }

    #[test]
    fn rows_that_came_unfold_and_cards_from_another_column_slide_from_its_side() {
        let old = [row("a", None, false), row("b", None, false)];
        let new = [
            row("b", None, false),
            row("c", None, false),
            row("d", None, false),
            row("e", None, false),
        ];
        // A list: what is new unfolds, what stayed doesn't move, in the new rows' order.
        assert_eq!(
            came_in(&old, &new, None),
            [("c".into(), 0.), ("d".into(), 0.), ("e".into(), 0.)]
        );
        // The board's third column (2): "c" was in the first, "d" in the fourth, "e" is new.
        let columns = HashMap::from([
            ("a".to_string(), 2),
            ("c".to_string(), 0),
            ("d".to_string(), 3),
        ]);
        assert_eq!(
            came_in(&old, &new, Some((&columns, 2))),
            [("c".into(), -1.), ("d".into(), 1.), ("e".into(), 0.)]
        );
        // The same rows again: nothing came.
        assert!(came_in(&new, &new, Some((&columns, 2))).is_empty());
    }

    #[test]
    fn arrivals_come_one_after_another_and_leave_with_their_rows() {
        let mut tree = TreeState::new();
        tree.update(spec(), None);
        let now = Instant::now();
        tree.arrive(vec![("a.rs:1".into(), 0.), ("b.rs".into(), -1.)], now);
        assert_eq!(tree.arrivals["a.rs:1"].since, now);
        assert_eq!(tree.arrivals["b.rs"].since, now + ARRIVAL_STEP);
        assert_eq!(tree.arrivals["b.rs"].curve(), motion::BOUNCE);
        // A row the plugin no longer sends no longer arrives.
        let mut without_b = spec();
        without_b.rows.truncate(3);
        tree.update(without_b, None);
        assert!(!tree.arrivals.contains_key("b.rs"));
    }

    #[test]
    fn another_root_or_mostly_new_elements_are_another_screen() {
        let view = |ids: &[&str]| View {
            elements: ids
                .iter()
                .map(|id| element(id, ElementKind::Column, vec![]))
                .collect(),
        };
        let list = view(&["root", "toolbar", "filter", "refresh", "issues"]);
        // A refresh of the same screen: a progress bar comes, the rest stays.
        assert!(!another_screen(
            &list,
            &view(&[
                "root",
                "toolbar",
                "filter",
                "refresh",
                "refreshing",
                "issues"
            ])
        ));
        // A task's details under a root named alike: most of the elements are new.
        let details = view(&["root", "toolbar", "back", "title", "properties", "comments"]);
        assert!(another_screen(&list, &details));
        assert!(another_screen(&details, &list));
        // Another root.
        assert!(another_screen(&list, &view(&["card", "toolbar"])));
        assert!(!another_screen(&view(&[]), &list));
    }

    #[test]
    fn bad_parents_go_to_the_top_level() {
        let mut tree = TreeState::new();
        tree.update(
            TreeSpec {
                rows: vec![
                    row("self", Some(0), true),
                    row("later", Some(2), true),
                    row("far", Some(99), true),
                ],
                empty_text: None,
                cards: false,
                two_line: false,
            },
            None,
        );
        assert_eq!(keys(&tree), ["self", "later", "far"]);
        assert!(tree.visible.iter().all(|v| v.depth == 0));
    }

    fn element(id: &str, kind: ElementKind, children: Vec<u32>) -> Element {
        Element {
            id: id.to_string(),
            kind,
            children,
        }
    }

    #[test]
    fn columns_with_a_tree_take_the_height_and_cycles_are_harmless() {
        let tree = ElementKind::Tree(TreeSpec {
            rows: Vec::new(),
            empty_text: None,
            cards: false,
            two_line: false,
        });
        let elements = vec![
            element("root", ElementKind::Column, vec![1, 2]),
            element("bar", ElementKind::Toolbar, vec![]),
            element("inner", ElementKind::Column, vec![3, 0]),
            element("items", tree, vec![]),
        ];
        assert_eq!(
            holds_tree(&elements, &Styles::new()),
            [true, false, true, true]
        );
        let looped = vec![element("a", ElementKind::Column, vec![0, 5])];
        assert_eq!(holds_tree(&looped, &Styles::new()), [false]);
    }

    #[test]
    fn a_row_of_columns_with_trees_holds_trees() {
        let tree = || {
            ElementKind::Tree(TreeSpec {
                rows: Vec::new(),
                empty_text: None,
                cards: false,
                two_line: false,
            })
        };
        // A board: a toolbar, then a row of columns — a heading and a tree each.
        let elements = vec![
            element("root", ElementKind::Column, vec![1, 2]),
            element("bar", ElementKind::Toolbar, vec![]),
            element("columns", ElementKind::Row, vec![3, 6]),
            element("open", ElementKind::Column, vec![4, 5]),
            element("open-head", ElementKind::Text(Vec::new()), vec![]),
            element("open-tree", tree(), vec![]),
            element("done", ElementKind::Column, vec![7]),
            element("done-tree", tree(), vec![]),
        ];
        assert_eq!(
            holds_tree(&elements, &Styles::new()),
            [true, false, true, true, false, true, true, true]
        );
        // Lists, not cards: the row doesn't scroll sideways.
        assert_eq!(holds_cards(&elements), [false; 8]);
    }

    #[test]
    fn a_row_of_columns_of_cards_holds_cards() {
        let cards = || {
            ElementKind::Tree(TreeSpec {
                rows: Vec::new(),
                empty_text: None,
                cards: true,
                two_line: false,
            })
        };
        let elements = vec![
            element("root", ElementKind::Column, vec![1, 2]),
            element("bar", ElementKind::Toolbar, vec![]),
            element("columns", ElementKind::Row, vec![3, 5]),
            element("open", ElementKind::Column, vec![4]),
            element("open-cards", cards(), vec![]),
            element("done", ElementKind::Column, vec![6]),
            element("done-cards", cards(), vec![]),
        ];
        assert_eq!(
            holds_cards(&elements),
            [true, false, true, true, true, true, true]
        );
        let mut tree = TreeState::new();
        tree.update(
            TreeSpec {
                rows: vec![row("TRACK-1", None, false)],
                empty_text: None,
                cards: true,
                two_line: false,
            },
            None,
        );
        assert_eq!(tree.row_height(), card_height(false, false));
    }

    #[test]
    fn cards_make_room_for_tags_and_buttons_when_some_row_has_them() {
        use flux_plugin::api::ui::RowAction;
        let tag = BadgeSpec {
            text: "backend".into(),
            tone: Tone::Accent,
            menu: false,
        };
        let take = RowAction {
            id: "take".into(),
            label: Some("Take to Work".into()),
            icon: None,
            tooltip: None,
            primary: true,
        };
        let mut tree = TreeState::new();
        let mut tagged = row("TRACK-1", None, false);
        tagged.tags = vec![tag];
        let mut plain = row("TRACK-2", None, false);
        tree.update(
            TreeSpec {
                rows: vec![tagged.clone(), plain.clone()],
                empty_text: None,
                cards: true,
                two_line: false,
            },
            None,
        );
        // One height for the whole column: the plain card keeps the tags' line empty.
        assert_eq!(tree.row_height(), card_height(true, false));
        assert!(card_height(true, false) > card_height(false, false));
        plain.actions = vec![take];
        tree.update(
            TreeSpec {
                rows: vec![tagged, plain],
                empty_text: None,
                cards: true,
                two_line: false,
            },
            None,
        );
        assert_eq!(tree.row_height(), card_height(true, true));
        assert!(card_height(true, true) > card_height(true, false));
        // A list's rows keep their height whatever they carry.
        tree.cards = false;
        assert_eq!(tree.row_height(), ROW_HEIGHT);
    }
}
