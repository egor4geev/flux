//! The list of a tab's tests: its rows, and what stays in place while they change.

use std::collections::HashSet;
use std::rc::Rc;

use flux_run::{TestFilter, TestId, TestRow, TestRun};
use gpui::{App, Context, ScrollStrategy, UniformListScrollHandle, point, prelude::*, px};

use crate::base::icons::IconName;
use crate::base::input::{InputEvent, TextInput};
use crate::i18n::tr;
use crate::run::ui::panel::{ListSpot, RowsKey, RunPanel, TestsList};

pub(in crate::run::ui::panel) const ROW_HEIGHT: f32 = 26.;

impl TestsList {
    pub(in crate::run::ui::panel) fn new(cx: &mut Context<RunPanel>) -> Self {
        let search = cx.new(|cx| {
            TextInput::new(tr("Filter tests…"), cx)
                .icon(IconName::Search)
                .compact()
        });
        let typing = cx.subscribe(&search, |panel, _, _: &InputEvent, cx| {
            panel.follow_sifting(cx)
        });
        Self {
            filter: TestFilter::All,
            search,
            whole_hint: true,
            _typing: typing,
            folded: HashSet::new(),
            folds: 0,
            rows: Rc::default(),
            key: None,
            group: None,
            shown: None,
            output_in_front: false,
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// The search says what it looks through where its hint has room for that.
    pub(in crate::run::ui::panel) fn hint(&mut self, whole: bool, cx: &mut App) {
        let hint = match whole {
            true => tr("Filter tests…"),
            false => tr("Filter…"),
        };
        if self.whole_hint != whole {
            self.whole_hint = whole;
            self.search
                .update(cx, |search, cx| search.set_placeholder(hint, cx));
        }
    }

    /// Makes the rows of `run` anew if anything they come from has changed. What is at the top of
    /// the list stays there when tests come in above it.
    pub(in crate::run::ui::panel) fn update(
        &mut self,
        run: &TestRun,
        shown: Option<&TestId>,
        started: Option<std::time::Instant>,
        changes: u64,
        cx: &App,
    ) {
        let key = RowsKey {
            run: started,
            changes,
            filter: self.filter,
            query: self.search.read(cx).text(),
            folds: self.folds,
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        let rows = Rc::new(run.rows(key.filter, &key.query, &self.folded));
        let same_view = self.key.as_ref().is_some_and(|old| {
            (old.run, old.filter, &old.query, old.folds)
                == (key.run, key.filter, &key.query, key.folds)
        });
        if same_view {
            self.keep_place(&rows);
        }
        let sifted = self
            .key
            .as_ref()
            .is_some_and(|old| (old.filter, &old.query) != (key.filter, &key.query));
        self.rows = rows;
        self.key = Some(key);
        if sifted {
            // The chosen test stays in sight; without it the list is read from the top.
            let line = self.spot(shown).line(&self.rows).unwrap_or(0);
            self.scroll.scroll_to_item(line, ScrollStrategy::Center);
        }
    }

    fn keep_place(&self, rows: &[TestRow]) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        let top = (-f32::from(offset.y) / ROW_HEIGHT).max(0.) as usize;
        let shift = moved(&self.rows, rows, top);
        if shift != 0 {
            handle.set_offset(point(offset.x, offset.y - px(shift as f32 * ROW_HEIGHT)));
        }
    }

    /// Where the keyboard is, with `shown` on the screen.
    pub(in crate::run::ui::panel) fn spot(&self, shown: Option<&TestId>) -> ListSpot {
        match &self.group {
            Some(group) => ListSpot::Group(group.clone()),
            None => ListSpot::of(shown),
        }
    }

    pub(in crate::run::ui::panel) fn toggle(&mut self, group: &TestId) {
        if !self.folded.remove(group) {
            self.folded.insert(group.clone());
        }
        self.folds += 1;
    }

    pub(in crate::run::ui::panel) fn choose_filter(&mut self, filter: TestFilter) {
        self.filter = filter;
    }

    pub(in crate::run::ui::panel) fn reveal(&self, spot: &ListSpot) {
        if let Some(line) = spot.line(&self.rows) {
            self.scroll.scroll_to_item(line, ScrollStrategy::Center);
        }
    }

    /// A test that came to the screen by itself (the first failed one) comes into sight in the list
    /// too, once.
    pub(in crate::run::ui::panel) fn follow(&mut self, shown: Option<&TestId>) {
        if self.shown.as_ref() != shown {
            self.shown = shown.cloned();
            self.reveal(&ListSpot::of(shown));
        }
    }
}

/// How many lines the row at line `top` has moved down from `old` to `new`.
fn moved(old: &[TestRow], new: &[TestRow], top: usize) -> isize {
    let Some(before) = ListSpot::at(old, top) else {
        return 0;
    };
    let now = before.line(new).unwrap_or(top);
    now as isize - top as isize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(groups: &[(&str, &[&str])]) -> Vec<TestRow> {
        let row = |path: Vec<&str>, group| TestRow {
            id: TestId::new("src/lib.rs", path),
            label: String::new(),
            group,
            status: None,
            time: None,
        };
        groups
            .iter()
            .flat_map(|(group, tests)| {
                let head = row(vec![group], Some(tests.len()));
                let tests = tests.iter().map(|test| row(vec![group, test], None));
                std::iter::once(head).chain(tests).collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn the_top_of_the_list_stays_when_tests_come_in_above_it() {
        let old = rows(&[("a", &["one"]), ("b", &["two", "three"])]);
        let new = rows(&[("a", &["one", "more", "last"]), ("b", &["two", "three"])]);
        // At the very top it stays at the top.
        assert_eq!(moved(&old, &new, 0), 0);
        assert_eq!(moved(&old, &new, 2), 0);
        assert_eq!(moved(&old, &new, 4), 2);
        // Out of the list: nothing to hold on to.
        assert_eq!(moved(&old, &new, 40), 0);
        assert_eq!(moved(&new, &old, 3), 0);
    }
}
