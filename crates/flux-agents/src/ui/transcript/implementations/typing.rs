//! Typing the agent's answers out: which answers are typed, what of them is in sight, and the timer
//! of the next letter. The session has every answer whole; only the transcript shows it by parts.
//!
//! The timer runs on the 30 fps grid of the conversation's other motion and only while letters are
//! due: it isn't set again before the chat is drawn, so a chat out of sight has none. What came
//! while nobody looked shows at once.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use flux_agent::{Entry, EntryId, EntryKind};
use gpui::{App, Context};

use crate::chat::AgentChat;
use crate::model::transcript::{stopped, typable};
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
        let changed = self.typing.changed.take();
        if !on {
            self.end_typing();
            return;
        }
        let away = changed.is_some_and(|since| since.elapsed() > AWAY);
        let answer = |entry: &&Entry| matches!(&entry.kind, EntryKind::Text { .. });
        let latest = entries.iter().rev().find(answer).map(|entry| entry.id);
        for entry in entries {
            let EntryKind::Text { streaming, .. } = &entry.kind else {
                continue;
            };
            let fresh = !away && fresh.contains(&entry.id);
            if (fresh || *streaming) && !self.typing.entries.contains_key(&entry.id) {
                self.typing
                    .entries
                    .insert(entry.id, TypedEntry::new(!fresh));
                self.typing.recount = true;
            }
        }
        let typing = &mut self.typing;
        typing.entries.retain(|id, typed| {
            let Some(at) = entries.iter().rposition(|entry| entry.id == *id) else {
                return false;
            };
            let EntryKind::Text { streaming, .. } = &entries[at].kind else {
                return false;
            };
            let after = &entries[at + 1..];
            typed.streaming = *streaming;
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
        let ended = self.typing.entries.drain().map(|(id, _)| id);
        self.typing.resized.extend(ended);
        self.typing.recount = !self.typing.resized.is_empty();
    }

    /// The text of `job` to parse: of an answer typed while it arrives, what can show already.
    pub(in crate::ui::transcript) fn typing_source<'a>(&self, job: &'a TextJob) -> Cow<'a, str> {
        let typed = self.typing.entries.get(&job.id);
        match typed.is_some_and(|typed| job.streaming && !typed.text.is_whole()) {
            true => Cow::Owned(typable(&job.text)),
            false => Cow::Borrowed(&job.text),
        }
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
        if typing.ticking {
            return;
        }
        let Some(wait) = self.next_letter(self.typing.speed.factor()) else {
            return;
        };
        self.typing.ticking = true;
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

    /// How long until the next letter of any answer.
    fn next_letter(&self, speed: f32) -> Option<Duration> {
        self.typing
            .entries
            .values()
            .filter_map(|typed| typed.text.wait(&typed.blocks, speed))
            .min()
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
        let mut typed_any = !on;
        if on {
            for (id, typed) in &mut state.typing.entries {
                if typed.advance(speed, now) {
                    state.typing.resized.push(*id);
                    typed_any = true;
                }
            }
        } else {
            state.end_typing();
        }
        if !typed_any && let Some(next) = state.next_letter(speed) {
            return Some(next);
        }
        for transcript in self.transcripts_mut() {
            transcript.typing.ticking = false;
        }
        if typed_any {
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
    use flux_agent::session::TurnSummary;
    use gpui::WeakEntity;
    use std::rc::Rc;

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

    #[test]
    fn only_a_new_answer_is_typed() {
        let mut state = state();
        let mut entries = vec![answer(1, "old answer", false), turn_end(2, None)];
        // The chat opens, starts again or reads its history: nothing is fresh.
        sync(&mut state, &entries, &[]);
        assert!(state.typing.entries.is_empty());
        assert!(state.next_letter(1.).is_none());

        entries.push(answer(3, "new answer", true));
        sync(&mut state, &entries, &[3]);
        assert_eq!(in_sight(&state, 1), None);
        assert_eq!(in_sight(&state, 3).as_deref(), Some(""));
        assert!(state.next_letter(1.).is_some());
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
        assert!(state.next_letter(1.).is_none());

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
        assert!(paused.next_letter(1.).is_none());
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
        assert!(state.next_letter(1.).is_none());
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
}
