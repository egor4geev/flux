use std::time::Duration;

use flux_git::LogFilter;
use gpui::prelude::*;
use gpui::{Context, Focusable, Window};

use crate::model::log::view::{format_day, frequent_authors, local_offset, parse_day};
use crate::ui::log::view::{Editing, FilterKind, GitLogView};
use flux_base::i18n::tr;
use flux_base::input::{InputEvent, TextInput};

/// Typing in the search field waits this long before the log is read again.
const SEARCH_DELAY: Duration = Duration::from_millis(300);

impl GitLogView {
    pub(in crate::ui::log::view) fn set_filter(
        &mut self,
        change: impl FnOnce(&mut LogFilter),
        cx: &mut Context<Self>,
    ) {
        let mut filter = self.filter.clone();
        change(&mut filter);
        if filter != self.filter {
            self.filter = filter;
            self.refilter(cx);
        }
    }

    pub(in crate::ui::log::view) fn search_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).text();
        self.search_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            this.update(cx, |this, cx| {
                let text = text.trim();
                let text = (!text.is_empty()).then(|| text.to_string());
                this.set_filter(|filter| filter.text = text, cx);
            })
            .ok();
        }));
    }

    pub(in crate::ui::log::view) fn reset_filters(&mut self, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.search_task = None;
        self.editing = None;
        self.set_filter(|filter| *filter = LogFilter::default(), cx);
    }

    /// A filter's value is typed in a little window under the filter: ↵ applies, Esc cancels.
    pub(in crate::ui::log::view) fn edit_filter(
        &mut self,
        kind: FilterKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (placeholder, text) = match kind {
            FilterKind::User => (tr("Name or e-mail"), self.filter.authors.join(", ")),
            FilterKind::Since => (
                tr("YYYY-MM-DD"),
                self.filter.since.map(format_day).unwrap_or_default(),
            ),
            FilterKind::Path => ("src/, README.md", self.filter.paths.join(", ")),
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx).compact();
            input.set_text(&text, cx);
            input.select_all(cx);
            input
        });
        let subscription = cx.subscribe(&input, |this, _, _: &InputEvent, cx| {
            if let Some(editing) = &mut this.editing {
                editing.wrong = false;
            }
            cx.notify()
        });
        window.focus(&input.focus_handle(cx));
        self.editing = Some(Editing {
            kind,
            input,
            position: self.filter_at,
            wrong: false,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// ↵ in the filter being typed.
    pub(in crate::ui::log::view) fn apply_editing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut editing) = self.editing.take() else {
            return;
        };
        let text = editing.input.read(cx).text();
        let list = |text: &str| -> Vec<String> {
            text.split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect()
        };
        match editing.kind {
            FilterKind::User => self.set_filter(|filter| filter.authors = list(&text), cx),
            FilterKind::Path => self.set_filter(
                |filter| {
                    filter.paths = list(&text)
                        .into_iter()
                        .map(|path| path.trim_start_matches("./").to_string())
                        .collect()
                },
                cx,
            ),
            FilterKind::Since => {
                let text = text.trim();
                if text.is_empty() {
                    self.set_filter(|filter| filter.since = None, cx);
                } else if let Some(day) = parse_day(text) {
                    let since = day - local_offset(day);
                    self.set_filter(|filter| filter.since = Some(since), cx);
                } else {
                    // Not a date: the field stays for a fix.
                    editing.wrong = true;
                    self.editing = Some(editing);
                    return cx.notify();
                }
            }
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::log::view) fn cancel_editing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.take().is_some() {
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    /// ↓ and ↵ in the search field: the keys go to the list.
    pub(in crate::ui::log::view) fn leave_search(&mut self, window: &mut Window) {
        window.focus(&self.focus_handle);
    }

    /// ⎋ in the search field: first the text goes, then the focus.
    pub(in crate::ui::log::view) fn clear_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search.read(cx).is_empty() {
            return self.leave_search(window);
        }
        self.search.update(cx, |search, cx| search.set_text("", cx));
    }

    /// The commits aren't a whole history: there is no graph to draw between them.
    pub(in crate::ui::log::view) fn has_gaps(&self) -> bool {
        let LogFilter {
            revs: _,
            text,
            authors,
            since,
            paths,
            ..
        } = &self.filter;
        text.is_some() || !authors.is_empty() || since.is_some() || !paths.is_empty()
    }

    /// The authors of the commits read so far, the most frequent first.
    pub(in crate::ui::log::view) fn frequent_authors(&self) -> Vec<String> {
        frequent_authors(&self.commits)
    }

    pub(in crate::ui::log::view) fn set_repo(&mut self, repo: usize, cx: &mut Context<Self>) {
        if repo == self.repo {
            return;
        }
        self.repo = repo;
        self.filter = LogFilter::default();
        self.selected.clear();
        self.refs_seen = None;
        self.read_labels(cx);
        self.read_me(cx);
        self.reload(cx);
    }
}
