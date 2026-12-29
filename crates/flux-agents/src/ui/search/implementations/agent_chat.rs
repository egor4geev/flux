use gpui::{AppContext, Context, Entity, Focusable, Window};

use crate::chat::AgentChat;
use crate::transcript;
use crate::ui::search::{ChatSearch, SearchMarks, SearchTexts, current_entry, find};
use flux_base::i18n::tr;
use flux_base::input::{InputEvent, TextInput};
use flux_base::markdown::Needle;
use flux_base::motion;

impl AgentChat {
    /// ⌘F: opens the bar (or takes the keyboard back to it) with the query selected.
    pub fn deploy_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_none() {
            // A bar still sliding away gives way to the new one, which slides from where it is.
            self.search_slide.closed = None;
            self.search_slide.slide(true);
            let query = cx.new(|cx| TextInput::new(tr("Find in Chat"), cx).borderless());
            let subscription = cx.subscribe_in(&query, window, Self::search_query_changed);
            self.search = Some(ChatSearch {
                query,
                case_sensitive: false,
                needle: Needle::default(),
                texts: SearchTexts::default(),
                found: Vec::new(),
                total: 0,
                current: None,
                stale: false,
                _subscription: subscription,
            });
        }
        if let Some(search) = &self.search {
            let query = search.query.clone();
            query.update(cx, |query, cx| query.select_all(cx));
            window.focus(&query.focus_handle(cx));
        }
        cx.notify();
    }

    /// Esc in the bar: closes it, the marks go, the keyboard returns to the message field (or to the
    /// subagent's view).
    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = self.search.take() else {
            return;
        };
        // The bar slides away, taking no input.
        self.search_slide.slide(false);
        self.search_slide.closed = motion::enabled().then_some(search);
        self.set_search_marks(None);
        if self.agents.is_empty() {
            self.focus_composer(window, cx);
        } else {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    pub fn search_is_open(&self) -> bool {
        self.search.is_some()
    }

    /// The conversation changed (or the view switched to a subagent and back): the matches are
    /// found again before the next frame.
    pub(crate) fn search_stale(&mut self) {
        if let Some(search) = &mut self.search {
            search.stale = true;
        }
    }

    fn search_query_changed(
        &mut self,
        _: &Entity<TextInput>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Changed => {
                self.run_search(true, cx);
                self.reveal_current(false, cx);
            }
        }
    }

    /// Searches the conversation in sight. `fresh` — a new query: the newest match becomes the
    /// current one; otherwise the current match keeps its place where it can.
    fn run_search(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        let needle = Needle::new(&search.query.read(cx).text(), search.case_sensitive);
        let mut texts = std::mem::take(&mut search.texts);
        let previous = (!fresh).then(|| current_entry(search)).flatten();
        let found = {
            let session = self.session().read(cx);
            let model = session.model();
            let scope = self.shown_transcript().scope;
            let entries = transcript::scope_entries(model, scope);
            find(entries, &model.info.cwd, &model.tasks, &needle, &mut texts)
        };
        let found = self.shown_transcript().matches_in_sight(found, &needle);
        let total: usize = found.iter().map(|(_, count)| count).sum();
        let current = if total == 0 {
            None
        } else if let Some((entry, local)) = previous {
            // The same match, if its entry still has it; else the nearest one before it.
            let mut index = 0;
            let mut kept = None;
            for (id, count) in &found {
                if *id == entry {
                    kept = Some(index + local.min(count - 1));
                    break;
                }
                index += count;
            }
            Some(kept.unwrap_or(total - 1))
        } else {
            Some(total - 1)
        };
        if let Some(search) = &mut self.search {
            search.needle = needle;
            search.texts = texts;
            search.found = found;
            search.total = total;
            search.current = current;
            search.stale = false;
        }
        let marks = self.search.as_ref().map(|search| SearchMarks {
            needle: search.needle.clone(),
            current: current_entry(search),
        });
        self.set_search_marks(marks);
        cx.notify();
    }

    /// ⌥⌘C: whether the case of the query matters. The keyboard stays in the field.
    pub(in crate::ui::search) fn toggle_search_case(&mut self, cx: &mut Context<Self>) {
        if let Some(search) = &mut self.search {
            search.case_sensitive = !search.case_sensitive;
            self.run_search(false, cx);
            self.reveal_current(false, cx);
        }
    }

    /// Searches again if the conversation changed since the last search.
    pub(crate) fn refresh_search(&mut self, cx: &mut Context<Self>) {
        if self.search.as_ref().is_some_and(|search| search.stale) {
            self.run_search(false, cx);
        }
    }

    /// The match above the current one (`up`, older) or below it; around at the ends.
    pub fn step_search(&mut self, up: bool, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        if search.total == 0 {
            return;
        }
        let current = search.current.unwrap_or(search.total - 1);
        search.current = Some(if up {
            current.checked_sub(1).unwrap_or(search.total - 1)
        } else if current + 1 >= search.total {
            0
        } else {
            current + 1
        });
        let marks = SearchMarks {
            needle: search.needle.clone(),
            current: current_entry(search),
        };
        self.set_search_marks(Some(marks));
        self.reveal_current(true, cx);
        cx.notify();
    }

    /// Brings the current match into view: gliding there (`glide`, a step to the next match), or at
    /// once — the first match of a query being typed follows the keys, as in the file's find bar.
    fn reveal_current(&mut self, glide: bool, cx: &mut Context<Self>) {
        let Some(entry) = self
            .search
            .as_ref()
            .and_then(current_entry)
            .map(|(entry, _)| entry)
        else {
            return;
        };
        let transcript = self.shown_transcript_mut();
        if glide {
            transcript.reveal(entry);
        } else {
            transcript.reveal_at_once(entry);
        }
        cx.notify();
    }

    /// The marks go to the transcript in sight; the others lose theirs.
    fn set_search_marks(&mut self, marks: Option<SearchMarks>) {
        let shown = self.agents.len();
        for (index, transcript) in self.transcripts_mut().enumerate() {
            let wanted = if index == shown { marks.clone() } else { None };
            if transcript.search != wanted {
                transcript.search = wanted;
                transcript.mail_search_collapsed = None;
                transcript.invalidate();
            }
        }
    }
}
