use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, EventEmitter, FocusHandle, Focusable,
    Render, UniformListScrollHandle, Window, div, px,
};

use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::Theme;
use crate::base::{components as ui, motion};
use crate::i18n::tr;
use crate::search::api::ProjectSearchEvent;
use crate::search::model::project_search::{
    NamedFiles, PreviewPlace, SearchFrame, Status, single_line_label,
};
use crate::search::ui::project_search::{
    Close, FocusEditor, NextField, OpenMatch, Preview, ProjectSearch, SelectFirstMatch,
    SelectLastMatch, SelectNextMatch, SelectNextPage, SelectPreviousMatch, SelectPreviousPage,
    ToggleCaseSensitive, ToggleRegex, ToggleWholeWord,
};

/// PageUp/PageDown step: this many matches.
const PAGE_MATCHES: usize = 10;

impl EventEmitter<ProjectSearchEvent> for ProjectSearch {}

impl ProjectSearch {
    pub fn new(root: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| {
            TextInput::new(tr("Search in project"), cx)
                .code()
                .borderless()
        });
        let mask = cx.new(|cx| {
            TextInput::new(tr("File mask: *.rs, !tests/"), cx)
                .code()
                .borderless()
        });
        let subscriptions = [&query, &mask].map(|input| {
            cx.subscribe_in(input, window, |this, _, event, _, cx| match event {
                InputEvent::Changed => this.schedule_search(cx),
            })
        });
        let status = if root.is_some() {
            Status::Idle
        } else {
            Status::NoRoot
        };
        Self {
            root,
            open: false,
            query,
            mask,
            case_sensitive: false,
            whole_word: false,
            regex: false,
            results: Vec::new(),
            collapsed: HashSet::new(),
            disclosure: motion::Disclosure::default(),
            closed: None,
            rows: Vec::new(),
            found: (0, 0),
            selected: None,
            selection_pinned: false,
            status,
            cancel: Arc::new(AtomicBool::new(false)),
            search: None,
            refresh: None,
            previous_focus: None,
            scroll: UniformListScrollHandle::new(),
            preview: Preview::default(),
            last_query: String::new(),
            masked: false,
            named: NamedFiles::default(),
            _subscriptions: subscriptions,
        }
    }

    /// New project root: the results are cleared; an open window with a query searches again.
    pub fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root;
        self.cancel_search();
        // The files by name go first: the rows are rebuilt without them.
        self.named.clear();
        self.named.paths = None;
        self.clear_results();
        self.preview = Preview::default();
        self.status = if self.root.is_some() {
            Status::Idle
        } else {
            Status::NoRoot
        };
        if self.open {
            self.walk_files(cx);
            self.schedule_search(cx);
        }
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// There is a query to come back to.
    pub(crate) fn has_query(&self, cx: &App) -> bool {
        !self.query.read(cx).is_empty()
    }

    /// The window as Workspace draws it over the islands (`window` — its frame): growing in as a
    /// dialog while open; once closed, fading out for [`motion::EXIT`], drawn but taking no input.
    /// `None` — not shown.
    pub(crate) fn present<E>(&self, window: E) -> Option<AnyElement>
    where
        E: Styled + IntoElement + 'static,
    {
        if self.open {
            return Some(motion::Appear::dialog().apply("project-search", window));
        }
        self.closed
            .filter(|since| motion::running(*since, motion::EXIT))?;
        let leaving = window.with_animation(
            "project-search-leaving",
            Animation::new(motion::EXIT.duration()),
            |window, t| motion::leaving_style(window, motion::EXIT.ease(t), (0.5, 0.)),
        );
        Some(motion::inert(leaving).into_any_element())
    }

    /// The window closed: it fades out.
    fn closing(&mut self) {
        if self.open {
            self.closed = motion::enabled().then(Instant::now);
        }
        self.open = false;
    }

    /// Where the keyboard goes when the window closes; `None` — to the active tab.
    pub(crate) fn take_previous_focus(&mut self) -> Option<FocusHandle> {
        self.previous_focus.take()
    }

    /// The keyboard is in one of the fields.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        [&self.query, &self.mask]
            .iter()
            .any(|input| input.focus_handle(cx).is_focused(window))
    }

    /// Tab: from the query to the file mask and back.
    fn next_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query.focus_handle(cx);
        let next = match query.is_focused(window) {
            true => &self.mask,
            false => &self.query,
        };
        next.update(cx, |input, cx| input.select_all(cx));
        window.focus(&next.focus_handle(cx));
    }

    /// cmd-shift-f: opens a closed window and moves focus to the query field (`seed` is the text
    /// for it, e.g. the selection); focuses an open window that does not have focus; closes a
    /// focused one.
    pub fn toggle(&mut self, seed: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let input_focus = self.query.focus_handle(cx);
        if self.open && self.typing(window, cx) {
            return self.close(cx);
        }
        let reopened = !self.open;
        self.open = true;
        // Files may have been added, removed or renamed while the window was hidden.
        if reopened {
            self.previous_focus = window.focused(cx);
            self.walk_files(cx);
        }
        let current = self.query.read(cx).text();
        match seed {
            // The new text starts the search by itself (`InputEvent::Changed`).
            Some(seed) if seed != current => {
                self.query.update(cx, |query, cx| query.set_text(&seed, cx));
            }
            // Files may have changed while the window was hidden.
            _ if reopened && !current.is_empty() => self.repeat_search(cx),
            _ => {}
        }
        self.query.update(cx, |query, cx| query.select_all(cx));
        window.focus(&input_focus);
        cx.notify();
    }

    /// Esc (in the window, or in the editor when there is nothing to clear there), ×, cmd-shift-f
    /// from the field, opening a match: the window hides and the keyboard goes back where it was —
    /// to the editor after opening a match.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.closing();
        cx.emit(ProjectSearchEvent::FocusEditor);
        cx.notify();
    }

    /// Hides the window without returning focus: a click outside the window, another window on top
    /// (the Workspace manages focus).
    pub fn hide(&mut self, cx: &mut Context<Self>) {
        self.closing();
        cx.notify();
    }
}

impl Render for ProjectSearch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.last_query = single_line_label(&self.query.read(cx).text());
        self.masked = !self.mask.read(cx).is_empty();
        let viewport = window.viewport_size();
        let frame = SearchFrame::new(f32::from(viewport.width), f32::from(viewport.height));
        let header = self.render_header(cx);
        let query = self.render_query(frame.width, cx);
        let results = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .py_1p5()
            .child(self.render_results(cx));
        let preview = match frame.preview {
            PreviewPlace::Hidden => None,
            place => self.render_preview(place, cx),
        };
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .when(frame.preview != PreviewPlace::Beside, |body| {
                body.flex_col()
            })
            .child(results)
            .children(preview);
        ui::window(ui)
            .key_context("ProjectSearch")
            .occlude()
            .mt(px(frame.top))
            .w(px(frame.width))
            .h(px(frame.height))
            .on_action(
                cx.listener(|this, _: &SelectNextMatch, _, cx| this.select_match(true, 1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectPreviousMatch, _, cx| this.select_match(false, 1, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| {
                this.select_match(true, PAGE_MATCHES, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPreviousPage, _, cx| {
                this.select_match(false, PAGE_MATCHES, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectFirstMatch, _, cx| {
                this.select_match(false, usize::MAX, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectLastMatch, _, cx| {
                this.select_match(true, usize::MAX, cx)
            }))
            .on_action(cx.listener(|this, _: &NextField, window, cx| this.next_field(window, cx)))
            .on_action(cx.listener(|this, _: &OpenMatch, _, cx| this.open_selected(cx)))
            .on_action(
                cx.listener(|_, _: &FocusEditor, _, cx| cx.emit(ProjectSearchEvent::FocusEditor)),
            )
            .on_action(cx.listener(|this, _: &Close, _, cx| this.close(cx)))
            .on_action(cx.listener(|this, _: &ToggleCaseSensitive, window, cx| {
                this.toggle_option(|this| &mut this.case_sensitive, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleWholeWord, window, cx| {
                this.toggle_option(|this| &mut this.whole_word, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleRegex, window, cx| {
                this.toggle_option(|this| &mut this.regex, window, cx)
            }))
            .child(header)
            .child(query)
            .child(body)
            .child(self.render_footer(frame.width, ui))
    }
}

impl Focusable for ProjectSearch {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl Drop for ProjectSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.named.cancel.store(true, Ordering::Relaxed);
    }
}
