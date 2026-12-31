use super::super::{Pause, Peer, Request, World};
use super::commands;
use crate::{
    api::*,
    services::wire::{self, list, optional, short},
};
use futures::channel::oneshot::Sender;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

fn thread(peer: &mut Peer, world: &mut World, raw: i64) -> ThreadId {
    peer.threads
        .entry(raw)
        .or_insert_with(|| DebugThread {
            id: ThreadId(world.number()),
            name: raw.to_string(),
            process: None,
            stop: None,
        })
        .id
}

fn forget(peer: &mut Peer, id: ThreadId) {
    peer.frames.retain(|_, (thread, _)| *thread != id);
    peer.variables.retain(|_, (thread, _)| *thread != Some(id));
    peer.pending.retain(
        |_, (request, _)| !matches!(request,Request::Stack(t,_)|Request::Exception(t) if *t==id),
    );
}
pub(in crate::services::session) fn resume(
    peer: &mut Peer,
    world: &mut World,
    raw: Option<i64>,
    body: &Value,
) {
    let all = body["allThreadsContinued"] != false;
    peer.revision += 1;
    peer.output_refs.clear();
    peer.latest_threads = 0;
    if all || peer.pause.as_ref().is_some_and(|p| p.thread == raw) {
        peer.pause = None
    }
    peer.variables.retain(|_, (id, _)| id.is_some());
    let ids: Vec<_> = peer
        .threads
        .iter_mut()
        .filter(|(k, _)| all || Some(**k) == raw)
        .map(|(_, t)| {
            t.stop = None;
            t.id
        })
        .collect();
    for id in ids {
        forget(peer, id)
    }
    world.publish(peer);
    world.status()
}

pub(in crate::services::session) fn stopped(peer: &mut Peer, world: &mut World, body: &Value) {
    peer.revision += 1;
    let reason = match body["reason"].as_str() {
        Some("step") => StopReason::Step,
        Some(
            "breakpoint" | "function breakpoint" | "data breakpoint" | "instruction breakpoint",
        ) => StopReason::Breakpoint,
        Some("entry") => StopReason::Entry,
        Some("exception") => StopReason::Exception,
        Some("pause") => StopReason::Pause,
        _ => StopReason::Other(short(&body["reason"])),
    };
    let numbers = list(&body["hitBreakpointIds"]);
    let breakpoints = peer.points.hit(world, peer.id, numbers);
    let stop = Stop {
        reason,
        breakpoints,
        text: optional(&body["text"]).or_else(|| optional(&body["description"])),
    };
    begin(
        peer,
        world,
        body["threadId"].as_i64(),
        stop,
        body["allThreadsStopped"] == true,
    )
}
fn begin(peer: &mut Peer, world: &mut World, raw: Option<i64>, stop: Stop, all: bool) {
    if let Some(mut old) = peer.pause.take()
        && !old.reported
    {
        world.publish(peer);
        if let Some(stack) = old.stack.take() {
            world.events.push(stack)
        }
        world.status()
    }
    peer.pause = Some(Pause {
        began: Instant::now(),
        thread: raw,
        stop: stop.clone(),
        all,
        stack_sent: false,
        reported: false,
        listed: false,
        stack: None,
    });
    peer.ask("threads", json!({}), Request::Threads);
    if let Some(raw) = raw {
        inspect(peer, world, raw, stop)
    }
}
fn inspect(peer: &mut Peer, world: &mut World, raw: i64, stop: Stop) {
    let id = thread(peer, world, raw);
    forget(peer, id);
    // Only the end of another thread's step may wait for this one's.
    if world.stepping == Some(id) || stop.reason != StopReason::Step {
        world.stepping = None;
    }
    if stop.reason == StopReason::Exception && peer.caps["supportsExceptionInfoRequest"] == true {
        peer.ask(
            "exceptionInfo",
            json!({"threadId":raw}),
            Request::Exception(id),
        );
    }
    if let Some(t) = peer.threads.get_mut(&raw) {
        t.stop = Some(stop)
    }
    commands::stack(peer, raw, id, 0)
}

pub(in crate::services::session) fn invalidate(peer: &mut Peer, _world: &mut World) {
    // Refresh stacks in place. A synthetic resume would clear the user's selection
    // and a second exceptionInfo request would append the same description again.
    let affected: Vec<_> = peer
        .threads
        .iter()
        .filter(|(_, t)| t.stop.is_some())
        .map(|(&raw, t)| (raw, t.id))
        .collect();
    peer.ask("threads", json!({}), Request::Threads);
    if let Some(pause) = peer.pause.as_mut() {
        pause.stack = None;
        pause.stack_sent = false;
    }
    for (raw, id) in affected {
        let loaded = peer.frames.values().any(|(t, _)| *t == id);
        forget(peer, id);
        if loaded || peer.pause.as_ref().is_some_and(|p| p.thread == Some(raw)) {
            commands::stack(peer, raw, id, 0)
        }
    }
}
fn threads(peer: &mut Peer, world: &mut World, body: &Value) {
    let was_paused = peer.threads.values().any(|t| t.stop.is_some());
    let mut seen = HashSet::new();
    for item in list(&body["threads"]) {
        let Some(raw) = item["id"].as_i64() else {
            continue;
        };
        seen.insert(raw);
        thread(peer, world, raw);
        if let Some(t) = peer.threads.get_mut(&raw) {
            t.name = short(&item["name"]);
        }
    }
    let focus = peer.pause.as_ref().and_then(|p| p.thread);
    if body["threads"].is_array() {
        let mut removed = vec![];
        peer.threads.retain(|raw, t| {
            if seen.contains(raw) || Some(*raw) == focus {
                return true;
            }
            removed.push(t.id);
            false
        });
        for id in removed {
            forget(peer, id)
        }
    }
    if let Some(pause) = peer.pause.as_mut() {
        pause.listed = true;
        let late = pause.reported;
        if pause.thread.is_none()
            && let Some(&raw) = peer.threads.keys().next()
        {
            pause.thread = Some(raw);
            let stop = pause.stop.clone();
            inspect(peer, world, raw, stop)
        }
        if late {
            mark_others(peer);
            world.publish(peer);
        }
    } else {
        world.publish(peer);
        if was_paused && !peer.threads.values().any(|t| t.stop.is_some()) {
            world.status()
        }
    }
}

pub(in crate::services::session) fn publish(peer: &mut Peer, world: &mut World) {
    let Some(p) = &peer.pause else { return };
    let ready = p.listed && (p.stack.is_some() || p.stack_sent);
    if p.reported {
        if ready && let Some(stack) = peer.pause.take().and_then(|p| p.stack) {
            world.events.push(stack)
        }
        return;
    }
    if !ready && p.began.elapsed() < Duration::from_millis(300) {
        return;
    }
    mark_others(peer);
    world.publish(peer);
    if let Some(p) = &mut peer.pause {
        p.reported = true;
        if let Some(stack) = p.stack.take() {
            p.stack_sent = true;
            world.events.push(stack)
        }
        if ready || p.listed && p.thread.is_none() {
            peer.pause = None
        }
    }
    world.paused()
}

fn mark_others(peer: &mut Peer) {
    if let Some(pause) = &peer.pause
        && pause.all
    {
        for (raw, t) in &mut peer.threads {
            if Some(*raw) != pause.thread && t.stop.is_none() {
                t.stop = Some(Stop {
                    reason: StopReason::WithOthers,
                    text: None,
                    breakpoints: vec![],
                });
            }
        }
    }
}

fn children(
    peer: &mut Peer,
    world: &mut World,
    owner: Option<ThreadId>,
    item: &Value,
) -> Option<VariablesRef> {
    let raw = item["variablesReference"].as_i64().filter(|n| *n > 0)?;
    let id = VariablesRef(world.number());
    peer.variables.insert(id, (owner, raw));
    Some(id)
}

/// Whether a refusal says nothing new. The threads are looked up for the list alone, and the program
/// may have ended just then; what was asked of a place is dropped when the program leaves it.
fn is_expected(peer: &Peer, refused: &Request) -> bool {
    let mut others = peer.pending.values().map(|(request, _)| request);
    match refused {
        Request::Threads | Request::Variables(..) | Request::Evaluate(..) => true,
        Request::Stack(..) | Request::Scopes(..) | Request::Exception(_) => {
            others.any(|request| matches!(request, Request::Resume(..)))
        }
        _ => false,
    }
}

/// To whoever asked past the events, else to the events.
fn deliver(world: &mut World, reply: Option<Sender<DebugEvent>>, event: DebugEvent) {
    match reply {
        Some(reply) => _ = reply.send(event),
        None => world.events.push(event),
    }
}

pub(in crate::services::session) fn response(
    peer: &mut Peer,
    world: &mut World,
    req: Request,
    body: &Value,
    error: Option<String>,
) {
    if matches!(req, Request::Scopes(frame, _) if !peer.frames.contains_key(&frame)) {
        return;
    }
    if let Request::Resume(raw, rev) = req
        && error.is_some()
        && rev == peer.revision
        && peer
            .threads
            .get(&raw)
            .is_some_and(|t| Some(t.id) == world.stepping)
    {
        world.stepping = None;
    }
    if let Some(text) = &error
        && !is_expected(peer, &req)
    {
        world.error(text.clone())
    }
    match req {
        Request::Resume(raw, rev) if rev == peer.revision && error.is_none() => {
            resume(peer, world, Some(raw), body)
        }
        Request::Threads => threads(peer, world, body),
        Request::Stack(thread, from) => stack(peer, world, thread, from, body),
        Request::Scopes(frame, reply) => {
            if let Some(&(id, _)) = peer.frames.get(&frame) {
                let scopes = list(&body["scopes"])
                    .iter()
                    .filter_map(|v| Some(wire::scope(v, children(peer, world, Some(id), v)?)))
                    .collect();
                deliver(world, reply, DebugEvent::Scopes { frame, scopes })
            }
        }
        Request::Variables(of, page, reply) => {
            let variables = if let Some(text) = error {
                Err(text)
            } else if let Some(&(owner, _)) = peer.variables.get(&of) {
                Ok(list(&body["variables"])
                    .iter()
                    .take(page.map_or(1000, |(_, n)| n))
                    .map(|v| wire::variable(v, children(peer, world, owner, v)))
                    .collect())
            } else {
                Err("Variables expired".into())
            };
            deliver(
                world,
                reply,
                DebugEvent::Variables {
                    of,
                    page,
                    variables,
                },
            )
        }
        Request::Evaluate(request, frame) => {
            let owner = frame.and_then(|id| peer.frames.get(&id).map(|v| v.0));
            let result = if let Some(text) = error {
                Err(text)
            } else if frame.is_some() && owner.is_none() {
                Err("Frame expired".into())
            } else {
                Ok(Evaluation {
                    indexed: body["indexedVariables"].as_u64().map(|n| n as usize),
                    value: optional(&body["result"]).unwrap_or_default(),
                    type_name: optional(&body["type"]),
                    children: children(peer, world, owner, body),
                })
            };
            world.events.push(DebugEvent::Evaluated { request, result })
        }
        Request::Exception(id) => {
            if let Some(t) = peer.threads.values_mut().find(|t| t.id == id)
                && let Some(stop) = t.stop.as_mut()
                && let Some(text) = optional(&body["description"])
                    .or_else(|| optional(&body["details"]["message"]))
                    .or_else(|| optional(&body["exceptionId"]))
            {
                stop.text = Some(match &stop.text {
                    Some(before) if before != &text => format!("{before}: {text}"),
                    _ => text,
                });
                if peer.pause.as_ref().is_none_or(|p| p.reported) {
                    world.publish(peer)
                }
            }
        }
        _ => {}
    }
}
pub(in crate::services::session) fn output(peer: &mut Peer, world: &mut World, body: &Value) {
    let kind = match body["category"].as_str() {
        Some("stdout") => OutputKind::Stdout,
        Some("stderr") => OutputKind::Stderr,
        Some("important") => OutputKind::Important,
        Some("telemetry") => return,
        _ => OutputKind::Console,
    };
    // Bound object handles even for a long-running program printing objects without a stop.
    let children = children(peer, world, None, body);
    if let Some(id) = children {
        peer.output_refs.push_back(id);
        if peer.output_refs.len() > 10_000
            && let Some(old) = peer.output_refs.pop_front()
        {
            peer.variables.remove(&old);
        }
    }
    let raw = body["output"].as_str().unwrap_or_default();
    if matches!(kind, OutputKind::Stdout | OutputKind::Stderr) {
        super::page::observe(peer, world, raw);
    }
    if body["group"] == "end" {
        peer.group = peer.group.saturating_sub(1)
    }
    let mut text = String::new();
    for part in raw.split_inclusive('\n') {
        if !peer.partial && peer.group > 0 {
            text.push_str(&"  ".repeat(peer.group))
        }
        text.push_str(part);
        peer.partial = !part.ends_with('\n');
    }
    if matches!(body["group"].as_str(), Some("start" | "startCollapsed")) {
        peer.group = (peer.group + 1).min(100);
    }
    if text.is_empty() && children.is_none() {
        return;
    }
    let mut place = wire::place(body);
    if let Some(ref mut loc) = place {
        world.paths.translate(loc)
    }
    world.events.push(DebugEvent::Output(DebugOutput {
        kind,
        text,
        place,
        children,
    }))
}

fn stack(peer: &mut Peer, world: &mut World, thread: ThreadId, from: usize, body: &Value) {
    let frames = list(&body["stackFrames"])
        .iter()
        .filter_map(|item| {
            let raw = item["id"].as_i64()?;
            let id = FrameId(world.number());
            peer.frames.insert(id, (thread, raw));
            let mut frame = wire::frame(item, id);
            world.paths.frame(&mut frame);
            Some(frame)
        })
        .collect();
    let event = DebugEvent::Frames {
        thread,
        from,
        frames,
        total: body["totalFrames"].as_u64().map(|n| n as usize),
    };
    if from == 0
        && let Some(p) = peer.pause.as_mut()
        && p.thread
            .and_then(|k| peer.threads.get(&k))
            .is_some_and(|t| t.id == thread)
    {
        p.stack = Some(event)
    } else {
        world.events.push(event)
    }
}
