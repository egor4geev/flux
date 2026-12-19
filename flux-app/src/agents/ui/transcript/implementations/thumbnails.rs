use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;
use std::time::Duration;

use flux_agent::EntryId;
use gpui::Context;
use gpui::prelude::*;

use crate::agents::chat::ClaudeChat;
use crate::agents::model::transcript::decode_thumbnail;
use crate::agents::ui::transcript::{DecodedThumb, PictureJob, TranscriptState};

/// A transcript not drawn this long lets all its thumbnails go.
pub(in crate::agents::ui::transcript) const THUMB_IDLE: Duration = Duration::from_secs(30);

/// Decodes the thumbnails asked for while drawing (in the background, read from the picture
/// cache), lets the least recently drawn go beyond [`THUMB_BUDGET`](crate::agents::ui::transcript::implementations::transcript_state::THUMB_BUDGET), and while any is held checks
/// every [`THUMB_IDLE`] whether the chat is still drawn — out of sight, all of them go.
pub(in crate::agents::ui::transcript) fn start_pictures(
    state: &mut TranscriptState,
    cx: &mut Context<ClaudeChat>,
) {
    let jobs: Vec<PictureJob> = state
        .wanted
        .borrow_mut()
        .drain()
        .map(|(_, job)| job)
        .collect();
    let scope = state.scope;
    for job in jobs {
        let key = job.key;
        let next = match state.images.get(&key) {
            None => DecodedThumb::Loading,
            Some(DecodedThumb::Released { width, height }) => DecodedThumb::Reloading {
                width: *width,
                height: *height,
            },
            Some(_) => continue,
        };
        state.images.insert(key, next);
        cx.spawn(async move |chat, cx| {
            let decoded = cx
                .background_spawn(async move {
                    decode_thumbnail(&job.data.load(), &job.media_type, job.max_side)
                })
                .await;
            chat.update(cx, |chat, cx| {
                let Some(state) = chat.transcript_for_scope_mut(scope) else {
                    return;
                };
                let thumb = match decoded {
                    Some((image, width, height)) => DecodedThumb::Ready {
                        image,
                        width,
                        height,
                    },
                    None => DecodedThumb::Failed,
                };
                if let Some(DecodedThumb::Ready { image: old, .. }) =
                    state.images.insert(key, thumb)
                {
                    cx.drop_image(old, None);
                }
                state.invalidate();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    state.trim_thumbnails(false, cx);
    let held = |state: &TranscriptState| {
        state
            .images
            .values()
            .any(|thumb| matches!(thumb, DecodedThumb::Ready { .. }))
    };
    if state.thumb_sweep || !held(state) {
        return;
    }
    state.thumb_sweep = true;
    cx.spawn(async move |chat, cx| {
        loop {
            cx.background_executor().timer(THUMB_IDLE).await;
            let done = chat
                .update(cx, |chat, cx| {
                    let Some(state) = chat.transcript_for_scope_mut(scope) else {
                        return true;
                    };
                    // Not drawn for a while: a chat in sight that didn't change, or one out of
                    // sight. Asked to draw; still not drawn at the next check — out of sight.
                    if state.last_drawn.get().elapsed() >= THUMB_IDLE {
                        if state.thumb_probe.get() {
                            state.trim_thumbnails(true, cx);
                        } else {
                            state.thumb_probe.set(true);
                            cx.notify();
                        }
                    }
                    let done = !held(state);
                    if done {
                        state.thumb_sweep = false;
                    }
                    done
                })
                .unwrap_or(true);
            if done {
                break;
            }
        }
    })
    .detach();
}

pub(in crate::agents::ui::transcript) fn hash_thumb_states(
    entry_id: EntryId,
    count: usize,
    state: &TranscriptState,
    hasher: &mut DefaultHasher,
) {
    for index in 0..count {
        let tag = state
            .images
            .get(&(entry_id, index))
            .map_or(0u8, DecodedThumb::tag);
        tag.hash(hasher);
    }
}
