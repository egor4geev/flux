//! Typing the agent's answers out: which answers are typed, what of them is in sight, and the timer
//! of the next letter. The session has every answer whole; only the transcript shows it by parts.
//!
//! The timer runs on the 30 fps grid of the conversation's other motion and only while letters are
//! due: it isn't set again before the chat is drawn, so a chat out of sight has none. What came
//! while nobody looked shows at once.

use std::borrow::Cow;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_agent::{Entry, EntryId, EntryKind};
use gpui::{App, Context};

use crate::chat::AgentChat;
use crate::model::transcript::{blocks_extent, stopped, typable};
use crate::ui::transcript::{Parsed, TextJob, TranscriptState, TypedEntry};
use flux_base::markdown::{self, Block, Needle};
use flux_base::settings::TypingSpeed;
use flux_base::{motion, settings};

/// Changes that waited longer than this to be drawn came to a chat out of sight.
const AWAY: Duration = Duration::from_secs(1);

/// The step of the grid the letters come on ([`gpui::until_next_animation_tick`]).
const TICK: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// Answers are typed out: the setting, and animations on.
pub(in crate::ui::transcript) fn typing_on(cx: &App) -> bool {
    motion::enabled() && settings::agents(cx).typing
}

fn speed(cx: &App) -> TypingSpeed {
    settings::agents(cx).typing_speed
}

/// The wait for the letter due in `wait`, on the grid.
fn on_grid(wait: Duration) -> Duration {
    let first = gpui::until_next_animation_tick();
    let more = wait.saturating_sub(first).as_secs_f32() / TICK.as_secs_f32();
    first + TICK * more.ceil() as u32
}

impl TranscriptState {
    /// Notes which of `entries` are typed out: answers that have just come (`fresh`) or are still
    /// being written. One that something newer follows is over.
    pub(in crate::ui::transcript) fn note_typing(
        &mut self,
        entries: &[Entry],
        fresh: &[EntryId],
        on: bool,
    ) {
        self.note_typing_at(entries, fresh, on, Instant::now());
    }

    pub(in crate::ui::transcript) fn note_typing_at(
        &mut self,
        entries: &[Entry],
        fresh: &[EntryId],
        on: bool,
        now: Instant,
    ) {
        let changed = self.typing.changed.take();
        if !on {
            self.end_typing();
            return;
        }
        let away = changed.is_some_and(|since| now.saturating_duration_since(since) > AWAY);
        let answer = |entry: &&Entry| matches!(&entry.kind, EntryKind::Text { .. });
        let latest = entries.iter().rev().find(answer).map(|entry| entry.id);
        for entry in entries {
            let EntryKind::Text { text, streaming } = &entry.kind else {
                continue;
            };
            let fresh = !away && fresh.contains(&entry.id);
            if (fresh || *streaming) && !self.typing.entries.contains_key(&entry.id) {
                self.typing
                    .entries
                    .insert(entry.id, TypedEntry::new(!fresh, text.len(), now));
                self.typing.recount = true;
            }
        }
        let typing = &mut self.typing;
        typing.entries.retain(|id, typed| {
            let Some(at) = entries.iter().rposition(|entry| entry.id == *id) else {
                return false;
            };
            let EntryKind::Text { text, streaming } = &entries[at].kind else {
                return false;
            };
            let after = &entries[at + 1..];
            typed.note_source(text.len(), *streaming, now);
            typed.last = after
                .iter()
                .all(|entry| matches!(entry.kind, EntryKind::TurnEnd(_) | EntryKind::Notice(_)));
            typed.cut_short = after.iter().any(|entry| match &entry.kind {
                EntryKind::TurnEnd(summary) => summary.is_error || stopped(summary),
                _ => false,
            });
            if typed.text.is_paused() {
                return true;
            }
            let over = typed.cut_short && !typed.text.is_replay();
            if (away || over) && typed.is_active() {
                typed.skip = true;
                typing.resized.push(*id);
                typing.recount = true;
            }
            if latest == Some(*id) {
                return true;
            }
            typing.resized.push(*id);
            typing.recount = true;
            false
        });
    }

    /// Every answer shows whole.
    fn end_typing(&mut self) {
        for (id, _) in self.typing.entries.drain() {
            // Parsed without the end that wasn't clear yet: the next sync parses all of it.
            if let Some(parsed) = self.texts.get_mut(&id) {
                parsed.len = usize::MAX;
            }
            self.typing.resized.push(id);
        }
        self.typing.recount = !self.typing.resized.is_empty();
    }

    /// The text of `job` to parse: of an answer typed while it arrives, what can show already.
    pub(in crate::ui::transcript) fn typing_source<'a>(&self, job: &'a TextJob) -> Cow<'a, str> {
        let typed = self.typing.entries.get(&job.id);
        match typed.is_some_and(|typed| job.streaming && !typed.settled && !typed.text.is_whole()) {
            true => Cow::Owned(typable(&job.text)),
            false => Cow::Borrowed(&job.text),
        }
    }

    /// Parses `job` into `self.texts`, never shortening what a settled streaming answer already
    /// showed when a continuation's `typable` prefix is shorter. Returns blocks to highlight when
    /// background syntax highlighting is needed.
    pub(in crate::ui::transcript) fn parse_text_job(
        &mut self,
        job: &TextJob,
    ) -> Option<Vec<Block>> {
        let source = self.typing_source(job);
        // Of a text cut short the whole is parsed once it is complete.
        let cut = matches!(source, Cow::Owned(_));
        let blocks = if job.breaks {
            markdown::parse_with_breaks(&source)
        } else {
            markdown::parse(&source)
        };
        if cut
            && let Some(typed) = self.typing.entries.get(&job.id)
            && blocks_extent(&blocks) < blocks_extent(&typed.blocks)
        {
            self.texts.insert(
                job.id,
                Parsed {
                    len: job.text.len(),
                    blocks: typed.blocks.clone(),
                    highlighted: false,
                    highlighting: false,
                },
            );
            return None;
        }
        let has_code = markdown::has_code(&blocks);
        let highlight = !job.streaming && has_code;
        self.texts.insert(
            job.id,
            Parsed {
                len: job.text.len(),
                blocks: Rc::new(blocks.clone()),
                highlighted: !has_code && !cut,
                highlighting: highlight,
            },
        );
        highlight.then_some(blocks)
    }

    /// The answers' parsed texts go to their typing, the list measures what grew, and the timer of
    /// the next letter is set.
    pub(in crate::ui::transcript) fn sync_typing(&mut self, cx: &mut Context<AgentChat>) {
        let now = Instant::now();
        let typing = &mut self.typing;
        typing.speed = speed(cx);
        for (id, typed) in &mut typing.entries {
            if let Some(parsed) = self.texts.get(id) {
                typed.take(&parsed.blocks);
            }
            // The timer's last letters were never drawn: the chat was out of sight since.
            let waited = typed.text.clock().is_some_and(|clock| {
                !typing.ticking && now.saturating_duration_since(clock) > AWAY
            });
            if waited {
                typed.catch_up();
                typing.resized.push(*id);
                typing.recount = true;
            }
            typed.text.start(&typed.blocks, now);
        }
        for id in std::mem::take(&mut typing.resized) {
            if let Some(index) = self.item_of.get(&id) {
                self.list.invalidate(*index..*index + 1);
            }
        }
        if std::mem::take(&mut typing.recount) && self.search.is_some() {
            let chat = cx.weak_entity();
            cx.defer(move |cx| {
                chat.update(cx, |chat, cx| {
                    chat.search_stale();
                    cx.notify();
                })
                .ok();
            });
        }
        let Some(wait) = self.timer_wait(now) else {
            return;
        };
        self.typing.ticking = true;
        self.typing.wakes = Some(now + wait);
        self.typing.timer = Some(cx.spawn(async move |chat, cx| {
            let mut wait = wait;
            loop {
                cx.background_executor().timer(on_grid(wait)).await;
                match chat.update(cx, |chat, cx| chat.type_on(cx)) {
                    Ok(Some(next)) => wait = next,
                    _ => break,
                }
            }
        }));
    }

    /// How long the timer to set waits; `None` when nothing is due or the one that runs is in time.
    pub(in crate::ui::transcript) fn timer_wait(&self, now: Instant) -> Option<Duration> {
        let running = self.typing.wakes.filter(|_| self.typing.ticking);
        if running.is_some_and(|at| at <= now + TICK) {
            return None;
        }
        let wait = self.next_wake(self.typing.speed.factor(), now)?;
        running
            .is_none_or(|at| now + wait + TICK < at)
            .then_some(wait)
    }

    /// How long until the next letter or until a quiet streaming answer settles.
    pub(in crate::ui::transcript) fn next_wake(
        &self,
        speed: f32,
        now: Instant,
    ) -> Option<Duration> {
        self.typing
            .entries
            .values()
            .filter_map(|typed| {
                let letter = typed.text.wait(&typed.blocks, speed);
                let settle = typed.settle_wait(now);
                match (letter, settle) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                }
            })
            .min()
    }

    /// Advances due letters and settles streaming answers that stayed quiet for `SETTLE`.
    pub(in crate::ui::transcript) fn tick_typing(
        &mut self,
        speed: f32,
        on: bool,
        now: Instant,
    ) -> bool {
        if !on {
            self.end_typing();
            self.invalidate();
            return true;
        }
        let mut typed_any = false;
        let mut settled_any = false;
        for (id, typed) in &mut self.typing.entries {
            if typed.advance(speed, now) {
                self.typing.resized.push(*id);
                typed_any = true;
            }
            if typed.settle_if_quiet(now) {
                if let Some(parsed) = self.texts.get_mut(id) {
                    parsed.len = usize::MAX;
                }
                self.typing.resized.push(*id);
                settled_any = true;
            }
        }
        if settled_any {
            self.invalidate();
        }
        typed_any || settled_any
    }

    /// The part of the answer `id` in sight, while it isn't all of it.
    fn typed_part(&self, id: EntryId) -> Option<&[Block]> {
        let typed = self.typing.entries.get(&id)?;
        typed.is_active().then_some(&typed.shown[..])
    }

    /// The blocks of the text `id` to draw.
    pub(in crate::ui::transcript) fn text_blocks<'a>(
        &'a self,
        id: EntryId,
        parsed: &'a Parsed,
    ) -> &'a [Block] {
        self.typed_part(id).unwrap_or(&parsed.blocks)
    }

    /// The search's matches by entry (`found`) without those not typed out yet.
    pub(crate) fn matches_in_sight(
        &self,
        found: Vec<(EntryId, usize)>,
        needle: &Needle,
    ) -> Vec<(EntryId, usize)> {
        let in_sight = |(id, count): (EntryId, usize)| {
            let count = match self.typed_part(id) {
                Some(shown) => markdown::block_texts(shown)
                    .iter()
                    .map(|text| markdown::occurrences(text, needle).len())
                    .sum(),
                None => count,
            };
            (count > 0).then_some((id, count))
        };
        found.into_iter().filter_map(in_sight).collect()
    }

    /// The answer the keys act on: the newest one being typed (`active`), or done with it.
    pub(in crate::ui::transcript) fn typed_answer(&self, active: bool) -> Option<EntryId> {
        let fits = |typed: &TypedEntry| match active {
            true => typed.is_active(),
            false => typed.can_type_again(),
        };
        let entries = self.typing.entries.iter();
        entries
            .filter(|(_, typed)| fits(typed))
            .map(|(id, _)| *id)
            .max()
    }
}

impl AgentChat {
    /// The timer of the letters: types what is due and has the chat drawn — or says how long to
    /// wait on, when nothing came. Drawing sets the timer again.
    fn type_on(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let (speed, on, now) = (speed(cx).factor(), typing_on(cx), Instant::now());
        let state = self.shown_transcript_mut();
        let changed = state.tick_typing(speed, on, now);
        if !changed && let Some(next) = state.next_wake(speed, now) {
            state.typing.wakes = Some(now + next);
            return Some(next);
        }
        for transcript in self.transcripts_mut() {
            transcript.typing.ticking = false;
        }
        if changed {
            self.search_stale();
            cx.notify();
        }
        None
    }

    /// Does `change` to the typing of the answer `id`; the chat is drawn anew.
    fn change_typing(
        &mut self,
        id: EntryId,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut TypedEntry),
    ) {
        let typing = &mut self.shown_transcript_mut().typing;
        let Some(typed) = typing.entries.get_mut(&id) else {
            return;
        };
        change(typed);
        // The timer may wait for a letter of another pace.
        typing.timer = None;
        typing.ticking = false;
        typing.resized.push(id);
        self.search_stale();
        cx.notify();
    }

    /// Pause and Continue: the letters stop where they are; the agent goes on with its work.
    pub(in crate::ui::transcript) fn pause_typing(&mut self, id: EntryId, cx: &mut Context<Self>) {
        self.change_typing(id, cx, |typed| match typed.text.is_paused() {
            true => typed.text.resume(),
            false => typed.text.pause(),
        });
    }

    /// Show in Full: the whole answer, and what is still to come of it as it comes.
    pub(in crate::ui::transcript) fn show_whole_answer(
        &mut self,
        id: EntryId,
        cx: &mut Context<Self>,
    ) {
        self.change_typing(id, cx, |typed| typed.text.show_whole());
        let state = self.shown_transcript_mut();
        // The part in sight was parsed without the end that wasn't clear yet.
        if let Some(parsed) = state.texts.get_mut(&id) {
            parsed.len = usize::MAX;
        }
        state.invalidate();
    }

    /// Type Again: the finished answer from its start, here only — the agent hears nothing.
    pub(in crate::ui::transcript) fn type_answer_again(
        &mut self,
        id: EntryId,
        cx: &mut Context<Self>,
    ) {
        self.change_typing(id, cx, TypedEntry::type_again);
        let state = self.shown_transcript_mut();
        // It points into text that isn't there now.
        if state.selection.as_ref().is_some_and(|it| it.entry == id) {
            state.selection = None;
        }
        if !state.at_bottom() {
            state.reveal(id);
        }
    }

    /// The next speed; every chat types at it from now on.
    pub(in crate::ui::transcript) fn change_typing_speed(&mut self, cx: &mut Context<Self>) {
        settings::update_agents(cx, |agents| {
            agents.typing_speed = agents.typing_speed.next();
        });
        let typing = &mut self.shown_transcript_mut().typing;
        typing.timer = None;
        typing.ticking = false;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::transcript::collect_texts;
    use flux_agent::session::TurnSummary;
    use gpui::WeakEntity;

    fn answer(id: EntryId, text: &str, streaming: bool) -> Entry {
        let kind = EntryKind::Text {
            text: text.to_string(),
            streaming,
        };
        Entry { id, kind }
    }

    fn turn_end(id: EntryId, reason: Option<&str>) -> Entry {
        let kind = EntryKind::TurnEnd(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.,
            is_error: reason.is_some(),
            reason: reason.map(str::to_string),
            errors: Vec::new(),
            new_lsp_errors: None,
        });
        Entry { id, kind }
    }

    /// A transcript without its chat, synced by hand.
    fn state() -> TranscriptState {
        TranscriptState::new(WeakEntity::new_invalid())
    }

    /// What a sync does for the typing.
    fn sync(state: &mut TranscriptState, entries: &[Entry], fresh: &[EntryId]) {
        state.note_typing(entries, fresh, true);
        for entry in entries {
            let EntryKind::Text { text, .. } = &entry.kind else {
                continue;
            };
            if let Some(typed) = state.typing.entries.get_mut(&entry.id) {
                typed.take(&Rc::new(markdown::parse(text)));
                typed.text.start(&typed.blocks, Instant::now());
            }
        }
    }

    fn in_sight(state: &TranscriptState, id: EntryId) -> Option<String> {
        state
            .typed_part(id)
            .map(|shown| markdown::block_texts(shown).concat())
    }

    /// Full streaming + settle + parse + typing loop driven by a synthetic clock.
    struct Harness {
        state: TranscriptState,
        now: Instant,
        entries: Vec<Entry>,
        on: bool,
    }

    impl Harness {
        fn new(initial: &str) -> Self {
            let mut harness = Self {
                state: state(),
                now: Instant::now(),
                entries: vec![answer(1, initial, true)],
                on: true,
            };
            harness.sync(&[1]);
            harness
        }

        fn sync(&mut self, fresh: &[EntryId]) {
            self.state
                .note_typing_at(&self.entries, fresh, self.on, self.now);
            let mut jobs = Vec::new();
            collect_texts(&self.entries, &self.state.texts, &mut jobs);
            for job in &jobs {
                self.state.parse_text_job(job);
            }
            for (id, typed) in &mut self.state.typing.entries {
                if let Some(parsed) = self.state.texts.get(id) {
                    typed.take(&parsed.blocks);
                }
                typed.text.start(&typed.blocks, self.now);
            }
            self.state.dirty = false;
        }

        fn append(&mut self, chunk: &str) {
            if let EntryKind::Text { text, .. } = &mut self.entries[0].kind {
                text.push_str(chunk);
            }
            self.sync(&[]);
        }

        fn finish_turn(&mut self) {
            if let EntryKind::Text { streaming, .. } = &mut self.entries[0].kind {
                *streaming = false;
            }
            self.entries.push(turn_end(2, None));
            self.sync(&[2]);
        }

        fn step(&mut self, delta: Duration) {
            self.now += delta;
            if self.state.tick_typing(1., true, self.now) && self.state.dirty {
                self.state.typing.changed = None;
                self.sync(&[]);
            }
        }

        fn drain(&mut self, step: Duration, limit: Duration) -> Vec<String> {
            let end = self.now + limit;
            let mut frames = vec![self.visible()];
            while self.now < end {
                let Some(wait) = self.state.next_wake(1., self.now) else {
                    break;
                };
                let advance = wait.max(step).min(end.saturating_duration_since(self.now));
                if advance.is_zero() {
                    break;
                }
                self.step(advance);
                frames.push(self.visible());
            }
            frames
        }

        fn visible(&self) -> String {
            match self.state.texts.get(&1) {
                Some(parsed) => markdown::block_texts(self.state.text_blocks(1, parsed)).concat(),
                None => String::new(),
            }
        }
    }

    #[test]
    fn only_a_new_answer_is_typed() {
        let mut state = state();
        let mut entries = vec![answer(1, "old answer", false), turn_end(2, None)];
        // The chat opens, starts again or reads its history: nothing is fresh.
        sync(&mut state, &entries, &[]);
        assert!(state.typing.entries.is_empty());
        assert!(state.next_wake(1., Instant::now()).is_none());

        entries.push(answer(3, "new answer", true));
        sync(&mut state, &entries, &[3]);
        assert_eq!(in_sight(&state, 1), None);
        assert_eq!(in_sight(&state, 3).as_deref(), Some(""));
        assert!(state.next_wake(1., Instant::now()).is_some());
    }

    #[test]
    fn what_came_out_of_sight_shows_at_once() {
        let mut state = state();
        sync(&mut state, &[answer(1, "one", true)], &[1]);
        let long_ago = Instant::now().checked_sub(AWAY * 2);
        state.typing.changed = long_ago;
        sync(&mut state, &[answer(1, "one two three", true)], &[]);
        assert_eq!(in_sight(&state, 1).as_deref(), Some("one two three"));
        // A finished one that came meanwhile isn't typed at all.
        state.typing.changed = long_ago;
        let entries = [answer(1, "one two three", false), answer(2, "four", false)];
        sync(&mut state, &entries, &[2]);
        assert!(state.typing.entries.is_empty());
    }

    #[test]
    fn a_stop_shows_everything_and_a_pause_holds() {
        let stopped = turn_end(2, Some("aborted_streaming"));
        let mut state = state();
        sync(&mut state, &[answer(1, "one two", true)], &[1]);
        sync(
            &mut state,
            &[answer(1, "one two", false), stopped.clone()],
            &[2],
        );
        assert_eq!(in_sight(&state, 1), None);
        assert_eq!(state.typed_answer(false), Some(1));
        assert!(state.next_wake(1., Instant::now()).is_none());

        // Typed again, it isn't stopped by the same end.
        if let Some(typed) = state.typing.entries.get_mut(&1) {
            typed.type_again();
        }
        sync(
            &mut state,
            &[answer(1, "one two", false), stopped.clone()],
            &[],
        );
        assert_eq!(state.typed_answer(true), Some(1));

        let mut paused = TranscriptState::new(WeakEntity::new_invalid());
        sync(&mut paused, &[answer(1, "one two", true)], &[1]);
        if let Some(typed) = paused.typing.entries.get_mut(&1) {
            typed.text.pause();
        }
        sync(&mut paused, &[answer(1, "one two", false), stopped], &[2]);
        assert_eq!(in_sight(&paused, 1).as_deref(), Some(""));
        assert!(paused.next_wake(1., Instant::now()).is_none());
        assert!(paused.typing.entries[&1].cut_short);
    }

    #[test]
    fn a_newer_answer_ends_the_typing_of_the_one_before() {
        let mut state = state();
        sync(&mut state, &[answer(1, "one", true)], &[1]);
        let entries = [answer(1, "one", false), answer(2, "two", true)];
        sync(&mut state, &entries, &[2]);
        assert_eq!(state.typing.entries.keys().collect::<Vec<_>>(), [&2]);
        assert!(state.typing.resized.contains(&1));
        // Animations switched off: everything shows, no timer is left.
        state.note_typing(&entries, &[], false);
        assert!(state.typing.entries.is_empty());
        assert!(state.next_wake(1., Instant::now()).is_none());
    }

    #[test]
    fn typing_switched_off_in_the_quiet_shows_the_end_too() {
        let whole = "Checking the build, found **impor";
        for by_timer in [false, true] {
            let mut chat = Harness::new(whole);
            chat.step(Duration::from_millis(100));
            if let Some(typed) = chat.state.typing.entries.get_mut(&1) {
                typed.text.pause();
            }
            chat.sync(&[]);
            assert!(chat.visible().len() < whole.len());
            if by_timer {
                assert!(chat.state.tick_typing(1., false, chat.now));
                assert!(chat.state.dirty, "nothing would parse the end");
            }
            chat.on = false;
            chat.sync(&[]);
            assert_eq!(chat.visible(), whole);
        }
    }

    #[test]
    fn a_search_finds_what_is_typed() {
        let mut state = state();
        sync(&mut state, &[answer(1, "one two one", false)], &[1]);
        let needle = Needle::new("one", false);
        assert!(state.matches_in_sight(vec![(1, 2)], &needle).is_empty());
        if let Some(typed) = state.typing.entries.get_mut(&1) {
            // "one t": ten steps of a letter at most.
            let now = Instant::now();
            typed.advance(1., now + Duration::from_millis(155));
        }
        let shown = in_sight(&state, 1).unwrap_or_default();
        assert!(shown.starts_with("one") && shown.len() < 10, "{shown}");
        assert_eq!(state.matches_in_sight(vec![(1, 2)], &needle), [(1, 1)]);
        // Entries that aren't typed keep their count.
        assert_eq!(state.matches_in_sight(vec![(7, 2)], &needle), [(7, 2)]);
    }

    #[test]
    fn quiet_streaming_answer_finishes_tail_after_pause() {
        for (sample, expected) in [
            ("Hello wor", "Hello wor"),
            ("Hello **wor", "Hello **wor"),
            ("run `cargo", "run `cargo"),
            ("Intro\n\n| Name | Value |\n", "Intro| Name | Value |"),
            ("Items:\n- fir", "Items:fir"),
        ] {
            let mut harness = Harness::new(sample);
            harness.drain(Duration::from_millis(33), Duration::from_secs(3));
            assert_eq!(harness.visible(), expected, "sample {sample:?}");
            assert!(
                !harness.state.typing.entries[&1].is_active(),
                "controls must disappear after settle for {sample:?}"
            );
            assert!(
                harness.state.next_wake(1., harness.now).is_none(),
                "no timer left after settle for {sample:?}"
            );
        }
    }

    #[test]
    fn continuation_after_pause_never_shortens_visible_text() {
        let cases = [
            ("Hello wor", "ld and more "),
            ("Hello **wor", "ld** and more "),
            ("run `cargo", " test` and more "),
            (
                "Intro\n\n| Name | Value |\n",
                "|---|---|\n| alpha | beta |\n",
            ),
            ("Intro\n| Name | Value |\n", "|---|---|\n| alpha | beta |\n"),
            ("Items:\n- fir", "st item\n- second "),
        ];
        for (head, tail) in cases {
            let mut harness = Harness::new(head);
            harness.drain(Duration::from_millis(33), Duration::from_secs(3));
            let mut last_len = harness.visible().len();
            assert!(last_len > 0, "head {head:?} must be visible after settle");

            for ch in tail.chars() {
                harness.append(&ch.to_string());
                let cur = harness.visible();
                assert!(
                    cur.len() >= last_len,
                    "shortened on {head:?} + {tail:?} at {ch:?}: {last_len} -> {} ({cur:?})",
                    cur.len()
                );
                last_len = cur.len();
                harness.step(Duration::from_millis(33));
                let after = harness.visible();
                assert!(
                    after.len() >= last_len,
                    "shortened after tick on {head:?} + {tail:?}: {last_len} -> {} ({after:?})",
                    after.len()
                );
                last_len = after.len();
            }
            for frame in harness.drain(Duration::from_millis(33), Duration::from_secs(4)) {
                assert!(
                    frame.len() >= last_len,
                    "shortened while draining {head:?} + {tail:?}: {last_len} -> {} ({frame:?})",
                    frame.len()
                );
                last_len = frame.len();
            }
            let full = format!("{head}{tail}");
            let expected = markdown::block_texts(&markdown::parse(&full)).concat();
            assert_eq!(harness.visible(), expected, "final text for {full:?}");
        }
    }

    /// The letters of `text`: markup turning into what it means (a list's number into its marker)
    /// doesn't change them.
    fn letters(text: &str) -> String {
        text.chars().filter(|char| char.is_alphabetic()).collect()
    }

    /// The answer goes quiet after `cut` characters, then goes on by `portion` characters: no frame
    /// has fewer characters or other letters than the one before.
    fn goes_on_after_quiet(answer: &str, cut: usize, portion: usize) {
        let chars: Vec<char> = answer.chars().collect();
        let head: String = chars[..cut].iter().collect();
        let mut harness = Harness::new(&head);
        harness.drain(Duration::from_millis(33), Duration::from_secs(20));
        assert_eq!(
            harness.visible(),
            markdown::block_texts(&markdown::parse(&head)).concat()
        );
        let mut last = harness.visible();
        let mut check = |shown: String| {
            assert!(
                shown.chars().count() >= last.chars().count()
                    && letters(&shown).starts_with(&letters(&last)),
                "after {head:?} by {portion}: {last:?} → {shown:?}"
            );
            last = shown;
        };
        for more in chars[cut..].chunks(portion) {
            harness.append(&more.iter().collect::<String>());
            check(harness.visible());
            harness.step(Duration::from_millis(33));
            check(harness.visible());
        }
        harness.drain(Duration::from_millis(33), Duration::from_secs(20));
        harness.finish_turn();
        harness.drain(Duration::from_millis(33), Duration::from_secs(20));
        assert_eq!(
            letters(&harness.visible()),
            letters(&markdown::block_texts(&markdown::parse(answer)).concat())
        );
    }

    #[test]
    fn an_answer_quiet_at_any_place_goes_on_without_a_step_back() {
        for answer in [
            "Вот **очень важное** слово и `код cargo` дальше по тексту, а потом ещё немного слов.",
            "Семья 👨‍👩‍👧‍👦, флаг 🇫🇮 и e\u{301} из двух знаков, затем обычный длинный хвост.",
            "План:\n\n- первый пункт списка\n- второй пункт списка\n1. третий\n\nКонец плана, всё.",
            "Итог:\n\n| Имя | Число |\n|---|---|\n| альфа | один |\n| бета | два |\n\nТаблица готова.",
            "Код:\n\n```rust\nfn main() {}\nlet a = 1;\n```\n\nПосле кода идёт объяснение словами.",
        ] {
            let length = answer.chars().count();
            for cut in 1..length {
                for portion in [1, 5] {
                    goes_on_after_quiet(answer, cut, portion);
                }
            }
        }
    }

    #[test]
    fn a_letter_is_not_kept_waiting_by_the_timer_of_the_quiet() {
        let mut harness = Harness::new("One ");
        harness.drain(Duration::from_millis(33), Duration::from_millis(300));
        let quiet = harness.state.timer_wait(harness.now).unwrap();
        assert!(quiet > Duration::from_millis(200), "{quiet:?}");
        harness.state.typing.ticking = true;
        harness.state.typing.wakes = Some(harness.now + quiet);
        // Nothing new: the timer that runs is the one needed.
        assert_eq!(harness.state.timer_wait(harness.now), None);
        // More text came: its letter is due long before the quiet would be over.
        harness.append("two three ");
        let letter = harness.state.timer_wait(harness.now).unwrap();
        assert!(letter <= Duration::from_millis(30), "{letter:?}");
        // The timer of a letter isn't set again by every drawing.
        harness.state.typing.wakes = Some(harness.now + letter);
        assert_eq!(harness.state.timer_wait(harness.now), None);
    }

    #[test]
    fn a_chat_out_of_sight_or_over_has_no_timer() {
        // Its timer fires, nothing is drawn after: the quiet comes once and nothing waits on.
        let mut hidden = Harness::new("Hello wor");
        hidden.drain(Duration::from_millis(33), Duration::from_millis(500));
        hidden.now += Duration::from_secs(1);
        assert!(hidden.state.tick_typing(1., true, hidden.now));
        assert_eq!(hidden.state.next_wake(1., hidden.now), None);
        assert!(!hidden.state.tick_typing(1., true, hidden.now));

        let mut over = Harness::new("Hello wor");
        over.finish_turn();
        over.drain(Duration::from_millis(33), Duration::from_secs(3));
        assert_eq!(over.visible(), "Hello wor");
        assert_eq!(over.state.next_wake(1., over.now), None);
    }

    #[test]
    fn only_a_complete_answer_with_code_goes_to_the_highlighter() {
        let code = "Run:\n\n```rust\nfn main() {}\n```\n";
        let job = |text: &str, streaming| TextJob {
            id: 1,
            text: text.into(),
            streaming,
            breaks: false,
        };
        let mut state = state();
        assert!(state.parse_text_job(&job(code, true)).is_none());
        assert!(!state.texts[&1].highlighted && !state.texts[&1].highlighting);
        assert!(state.parse_text_job(&job(code, false)).is_some());
        assert!(!state.texts[&1].highlighted && state.texts[&1].highlighting);
        assert!(state.parse_text_job(&job("Only words.", false)).is_none());
        assert!(state.texts[&1].highlighted && !state.texts[&1].highlighting);
    }

    #[test]
    fn turn_end_after_pause_does_not_retype_and_pause_holds() {
        let mut harness = Harness::new("Hello wor");
        harness.drain(Duration::from_millis(33), Duration::from_secs(3));
        assert_eq!(harness.visible(), "Hello wor");
        assert!(!harness.state.typing.entries[&1].is_active());

        // Turn closes without extra text: nothing types a second time, Type Again appears.
        harness.finish_turn();
        assert_eq!(harness.visible(), "Hello wor");
        assert!(!harness.state.typing.entries[&1].is_active());
        assert!(harness.state.typing.entries[&1].can_type_again());
        assert!(harness.state.next_wake(1., harness.now).is_none());

        // Paused stream stays paused even after well over 600 ms.
        let mut paused = Harness::new("Hello wor");
        paused.step(Duration::from_millis(66));
        paused
            .state
            .typing
            .entries
            .get_mut(&1)
            .unwrap()
            .text
            .pause();
        let held = paused.visible();
        assert!(paused.state.next_wake(1., paused.now).is_none());
        paused.step(Duration::from_secs(2));
        assert_eq!(paused.visible(), held);
        assert!(paused.state.typing.entries[&1].is_active());

        // Resuming settles and finishes the whole text.
        paused
            .state
            .typing
            .entries
            .get_mut(&1)
            .unwrap()
            .text
            .resume();
        paused.sync(&[]);
        paused.drain(Duration::from_millis(33), Duration::from_secs(3));
        assert_eq!(paused.visible(), "Hello wor");
        assert!(!paused.state.typing.entries[&1].is_active());
    }
}
