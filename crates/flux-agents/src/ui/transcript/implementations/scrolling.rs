use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use flux_agent::{Entry, EntryId, EntryKind};
use gpui::{App, Context, Entity, ListOffset, WeakEntity, px};

use crate::chat::AgentChat;
use crate::model::transcript::{
    FoldKey, Item, StepRow, agent_running, chat_items, find_tool, is_hidden, is_long_run, is_step,
    item_index, plugin_of, scope_entries, step_rows,
};
use crate::session::AgentSession;
use crate::ui::transcript::{
    GlideTo, Parsed, Redraw, TextJob, TranscriptState, collect_texts, item_fingerprint,
    start_pictures, typing_on,
};
use flux_base::markdown::{self, Block};
use flux_base::motion;

/// Space kept above (or below) an entry a click brings into sight.
const REVEAL_MARGIN: f32 = 48.;

/// More entries than this arriving in one sync are a conversation loading, not Claude talking:
/// they simply appear.
const MAX_ARRIVALS: usize = 6;

/// The place a view comes back to in a conversation read again of `items` items: the same item
/// and offset, within the list; nowhere in an empty one.
fn returned_place(place: ListOffset, items: usize) -> Option<ListOffset> {
    (items > 0).then(|| ListOffset {
        item_ix: place.item_ix.min(items - 1),
        offset_in_item: place.offset_in_item,
    })
}

/// Has the changed items measured again — until then they keep their heights, and the view its
/// place; new ones are added at the end.
fn splice_changed(state: &mut TranscriptState, fingerprints: &[u64]) {
    let old = std::mem::take(&mut state.fingerprints);
    let common = old.len().min(fingerprints.len());
    let mut index = 0;
    while index < common {
        if old[index] == fingerprints[index] {
            index += 1;
            continue;
        }
        let start = index;
        while index < common && old[index] != fingerprints[index] {
            index += 1;
        }
        state.list.invalidate(start..index);
    }
    if fingerprints.len() > old.len() {
        state
            .list
            .splice(old.len()..old.len(), fingerprints.len() - old.len());
    } else if fingerprints.len() < old.len() {
        state.list.splice(fingerprints.len()..old.len(), 0);
    }
}

/// Brings the list up to date with the session: new and changed items are measured again,
/// changed texts parsed, complete ones highlighted in the background, new pictures decoded.
pub fn sync(
    state: &mut TranscriptState,
    session: &Entity<AgentSession>,
    cx: &mut Context<AgentChat>,
) {
    state.step_glide();
    state.settle_match();
    start_pictures(state, cx);
    if !state.dirty {
        state.sync_typing(cx);
        return;
    }
    state.dirty = false;
    let typing = typing_on(cx);
    let mut texts = Vec::new();
    let finds = state.reveal.is_some() && state.reveal == state.search_current();
    let loading = session.read(cx).is_loading();
    let (fingerprints, user_sent, reveal) = {
        let model = session.read(cx).model();
        let tools = session.read(cx).plugin_tools();
        let entries = scope_entries(model, state.scope);
        let owner = |entry: &Entry| plugin_of(entry, tools);
        // A subagent's view has no cards for the calls it asks about.
        let cards = state.scope.is_none();
        let items = chat_items(entries, cards);
        state.item_of = item_index(entries, &items);
        // The entry to reveal opens the group that holds it before the items are measured.
        let reveal = state.reveal.take().and_then(|id| {
            let index = *state.item_of.get(&id)?;
            if let Item::Group { start, end } = items[index] {
                let run = &entries[start..end];
                open_steps(state, run, &step_rows(run, cards, &owner), id);
            }
            Some(index)
        });
        let working = match state.scope {
            None => model.status.is_working(),
            Some(tool) => find_tool(&model.entries, tool).is_some_and(agent_running),
        };
        let fresh = fresh_entries(state, entries, loading);
        state.note_typing(entries, &fresh, typing);
        note_arrivals(state, entries, loading, fresh);
        note_live_group(state, entries, &items, working, &|run| {
            is_long_run(&step_rows(run, cards, &owner))
        });
        let fingerprints: Vec<u64> = (0..items.len())
            .map(|index| item_fingerprint(entries, &items, index, working, state))
            .collect();
        collect_texts(entries, &state.texts, &mut texts);
        // The user's own new message (or `!` command) brings the view to the end.
        let user_sent = entries[state.entry_count.min(entries.len())..]
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::User(_) | EntryKind::Shell(_)));
        state.entry_count = entries.len();
        state.items = items;
        (fingerprints, user_sent, reveal)
    };

    splice_changed(state, &fingerprints);
    state.fingerprints = fingerprints;
    // The conversation read again after being let go: back to where the view was (its messages
    // all look new to the fresh list, they don't bring the view down).
    let returned = (!loading)
        .then(|| state.return_to.take())
        .flatten()
        .and_then(|place| returned_place(place, state.items.len()));
    if let Some(place) = returned {
        state.glide.set(None);
        state.list.scroll_to(place);
    } else if user_sent {
        state.scroll_to_bottom();
    }
    let at_once = std::mem::take(&mut state.reveal_at_once);
    if finds && reveal.is_some() {
        state.seek_match(!at_once);
    }
    // The item of a match may be in view already: then only the match moves the view.
    if let Some(index) = reveal.filter(|index| !finds || !state.in_view(*index)) {
        reveal_item(state, index, at_once);
    }

    parse_texts(state, texts, cx);
    state.sync_typing(cx);
}

/// Parses the texts that changed; the code in complete ones gets its colors in the background.
fn parse_texts(state: &mut TranscriptState, texts: Vec<TextJob>, cx: &mut Context<AgentChat>) {
    let scopes = if texts.iter().any(|text| !text.streaming) {
        markdown::scopes(cx)
    } else {
        Vec::new()
    };
    for text in texts {
        let source = state.typing_source(&text);
        // Of a text cut short the whole is parsed once it is complete.
        let cut = matches!(source, Cow::Owned(_));
        let blocks = markdown::parse(&source);
        let has_code = blocks.iter().any(|block| matches!(block, Block::Code(_)));
        let highlight = !text.streaming && has_code;
        state.texts.insert(
            text.id,
            Parsed {
                len: text.text.len(),
                blocks: Rc::new(blocks.clone()),
                highlighted: !has_code && !cut,
                highlighting: highlight,
            },
        );
        if highlight {
            let (id, len, scopes) = (text.id, text.text.len(), scopes.clone());
            cx.spawn(async move |chat, cx| {
                let highlighted = cx
                    .background_executor()
                    .spawn(async move {
                        let mut blocks = blocks;
                        markdown::highlight(&mut blocks, None, &scopes);
                        blocks
                    })
                    .await;
                chat.update(cx, |chat, cx| {
                    // The session's view and a subagent's may both show the text.
                    let highlighted = Rc::new(highlighted);
                    let mut done = false;
                    for transcript in chat.transcripts_mut() {
                        if let Some(parsed) = transcript.texts.get_mut(&id)
                            && parsed.len == len
                        {
                            parsed.blocks = highlighted.clone();
                            parsed.highlighted = true;
                            parsed.highlighting = false;
                            done = true;
                        }
                    }
                    if done {
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }
}

/// The entries that arrived since the last sync. Not arrivals: what the
/// first sync finds, a saved conversation being read or joining this one (it comes first, under
/// new ids — before what was known), a batch (a conversation loading).
fn fresh_entries(state: &TranscriptState, entries: &[Entry], loading: bool) -> Vec<EntryId> {
    if !state.synced || state.loading || loading {
        return Vec::new();
    }
    let newest = state.newest;
    let is_new = |entry: &Entry| newest.is_none_or(|newest| entry.id > newest);
    let known = entries.iter().position(|entry| !is_new(entry));
    entries
        .iter()
        .enumerate()
        .filter(|(index, entry)| is_new(entry) && known.is_none_or(|known| *index > known))
        .map(|(_, entry)| entry.id)
        .collect()
}

/// Notes the `fresh` entries, so they appear.
fn note_arrivals(
    state: &mut TranscriptState,
    entries: &[Entry],
    loading: bool,
    fresh: Vec<EntryId>,
) {
    state
        .arrived
        .retain(|_, since| motion::running(*since, motion::BOUNCE));
    if motion::enabled() && fresh.len() <= MAX_ARRIVALS {
        let now = Instant::now();
        state.arrived.extend(fresh.into_iter().map(|id| (id, now)));
    }
    state.synced = true;
    state.loading = loading;
    state.newest = entries.iter().map(|entry| entry.id).max().max(state.newest);
}

/// Brings the item `index` into view: gliding, or `at_once`.
fn reveal_item(state: &TranscriptState, index: usize, at_once: bool) {
    if at_once {
        state.glide.set(None);
    }
    // Not flush with the edge: a little of what's around shows too.
    let from = state.view_top();
    let top = state.list.logical_scroll_top();
    state.list.scroll_to_reveal_item(index);
    let moved = state.list.logical_scroll_top();
    if (moved.item_ix, moved.offset_in_item) == (top.item_ix, top.offset_in_item) {
        return;
    }
    state.list.scroll_by(px(if index <= top.item_ix {
        -REVEAL_MARGIN
    } else {
        REVEAL_MARGIN
    }));
    // A place past the end (the margin under the last entry) is drawn at the end: the glide
    // toward it stops there a little early.
    if !at_once {
        let to = state.list.logical_scroll_top();
        let target = state.list_top();
        state.glide_from(GlideTo::Place(to.item_ix, to.offset_in_item), from, target);
    }
}

/// Opens what hides the step `id` of a run: the run, when it is long, and the line the step
/// shares.
fn open_steps(state: &mut TranscriptState, run: &[Entry], rows: &[StepRow], id: EntryId) {
    let Some(first) = rows.first() else {
        return;
    };
    if is_long_run(rows) {
        state.opened.insert(FoldKey::Group(first.lead(run)), true);
    }
    let shared = rows.iter().find(|row| {
        row.entries().len() > 1 && row.entries().iter().any(|index| run[*index].id == id)
    });
    if let Some(row) = shared {
        state.opened.insert(FoldKey::Row(row.lead(run)), true);
    }
}

/// The long run open while its turn runs closes by itself once something follows it or the turn
/// ends: it folds away — on the tick, as that happens while the agent streams.
fn note_live_group(
    state: &mut TranscriptState,
    entries: &[Entry],
    items: &[Item],
    working: bool,
    is_long: &dyn Fn(&[Entry]) -> bool,
) {
    let live = match items.last() {
        Some(Item::Group { start, end }) if working && is_long(&entries[*start..*end]) => entries
            [*start..*end]
            .iter()
            .find(|entry| is_step(&entry.kind) && !is_hidden(&entry.kind))
            .map(|entry| entry.id),
        _ => None,
    };
    if let Some(previous) = state.live_group.filter(|previous| live != Some(*previous))
        && !state.opened.contains_key(&FoldKey::Group(previous))
    {
        state.fold(FoldKey::Group(previous), false, Redraw::Tick);
    }
    state.live_group = live;
}

/// Draws the conversation again at the next tick of the 30 fps grid the streamed text redraws on
/// (`AgentSession::redraw_on_tick`) — once, however many of its rows ask.
pub(in crate::ui::transcript) fn request_tick(
    chat: &WeakEntity<AgentChat>,
    pending: &Rc<Cell<bool>>,
    cx: &mut App,
) {
    if pending.replace(true) {
        return;
    }
    let (chat, pending) = (chat.clone(), pending.clone());
    let wait = gpui::until_next_animation_tick();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(wait).await;
        pending.set(false);
        chat.update(cx, |_, cx| cx.notify()).ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reread_conversation_returns_to_its_place() {
        let place = ListOffset {
            item_ix: 40,
            offset_in_item: px(12.),
        };
        let back = returned_place(place, 100).unwrap();
        assert_eq!((back.item_ix, back.offset_in_item), (40, px(12.)));
        // Fewer items than before: the last one; none at all: nowhere yet.
        assert_eq!(returned_place(place, 10).unwrap().item_ix, 9);
        assert!(returned_place(place, 0).is_none());
    }
}
