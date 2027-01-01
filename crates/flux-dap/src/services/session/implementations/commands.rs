use super::super::{Motion, Order, Peer, Request, World};
use super::points;
use crate::api::*;
use futures::channel::oneshot::Sender;
use serde_json::json;
use std::{collections::BTreeMap, time::Instant};

pub(in crate::services::session) fn dispatch(
    peers: &mut BTreeMap<u64, Peer>,
    world: &mut World,
    order: Order,
) {
    let Order { command, reply } = order;
    match command {
        DebugCommand::Breakpoints(points) => {
            world.points = points;
            for peer in peers.values_mut().filter(|p| p.ready) {
                points::sync(peer, world)
            }
        }
        DebugCommand::Exceptions(filters) => {
            world.filters = Some(filters);
            for peer in peers.values_mut().filter(|p| p.ready) {
                peer.exceptions(world)
            }
        }
        DebugCommand::Variables { of, page } => variables(peers, world, of, page, reply),
        DebugCommand::Scopes(frame) => {
            for peer in peers.values_mut() {
                if let Some((_, raw)) = peer.frames.get(&frame) {
                    peer.ask(
                        "scopes",
                        json!({"frameId":raw}),
                        Request::Scopes(frame, reply),
                    );
                    return;
                }
            }
        }
        DebugCommand::Evaluate {
            request,
            expression,
            frame,
            context,
        } => evaluate(peers, world, request, &expression, frame, context),
        DebugCommand::Frames { thread, .. }
        | DebugCommand::Step(thread, _)
        | DebugCommand::Pause(thread)
        | DebugCommand::Continue(thread) => of_thread(peers, world, thread, command),
        DebugCommand::Stop => {}
    }
}

/// Asks the adapter that has the frame; without one, the first that runs something.
fn evaluate(
    peers: &mut BTreeMap<u64, Peer>,
    world: &mut World,
    request: u64,
    expression: &str,
    frame: Option<FrameId>,
    context: EvaluateContext,
) {
    let target = frame
        .is_none()
        .then(|| peers.values().find(|p| !p.threads.is_empty()).map(|p| p.id))
        .flatten();
    for peer in peers
        .values_mut()
        .filter(|peer| target.is_none_or(|id| peer.id == id))
    {
        let context = match context {
            EvaluateContext::Hover => "hover",
            EvaluateContext::Watch => "watch",
            EvaluateContext::Console => "repl",
        };
        let mut args = json!({"expression":expression,"context":context});
        if let Some(id) = frame {
            let Some((_, raw)) = peer.frames.get(&id) else {
                continue;
            };
            args["frameId"] = json!(raw)
        }
        if peer.caps.is_null() {
            continue;
        }
        peer.ask("evaluate", args, Request::Evaluate(request, frame));
        return;
    }
    world.events.push(DebugEvent::Evaluated {
        request,
        result: Err("Frame unavailable".into()),
    })
}

/// What is about one thread: its calls, or its going on and standing still.
fn of_thread(
    peers: &mut BTreeMap<u64, Peer>,
    world: &mut World,
    thread: ThreadId,
    command: DebugCommand,
) {
    for peer in peers.values_mut() {
        if let Some((&raw, t)) = peer.threads.iter().find(|(_, t)| t.id == thread) {
            if let DebugCommand::Frames { from, .. } = command {
                if t.stop.is_some() {
                    stack(peer, raw, thread, from)
                }
                return;
            }
            if matches!(command, DebugCommand::Step(..)) {
                world.stepping = Some(thread)
            } else if world.stepping == Some(thread) {
                world.stepping = None
            }
            if let DebugCommand::Pause(_) = command {
                // Told to go on a moment ago, it hasn't gone yet: it is to stand.
                peer.motion = None;
                peer.ask("pause", json!({"threadId":raw}), Request::Pause);
            } else {
                peer.motion = Some(Motion {
                    verb: motion(command),
                    thread: raw,
                    asked: Instant::now(),
                });
                peer.go(world)
            }
            return;
        }
    }
}

pub(in crate::services::session) fn stack(peer: &mut Peer, raw: i64, id: ThreadId, from: usize) {
    peer.ask(
        "stackTrace",
        json!({"threadId":raw,"startFrame":from,"levels":20}),
        Request::Stack(id, from),
    );
}

fn motion(command: DebugCommand) -> &'static str {
    match command {
        DebugCommand::Step(_, Step::Into) => "stepIn",
        DebugCommand::Step(_, Step::Out) => "stepOut",
        DebugCommand::Step(_, Step::Over) => "next",
        _ => "continue",
    }
}

fn variables(
    peers: &mut BTreeMap<u64, Peer>,
    world: &mut World,
    of: VariablesRef,
    page: Option<(usize, usize)>,
    reply: Option<Sender<DebugEvent>>,
) {
    for peer in peers.values_mut() {
        if let Some((_, raw)) = peer.variables.get(&of) {
            let mut args = json!({"variablesReference":raw});
            if let Some((from, count)) = page {
                args["start"] = json!(from);
                args["count"] = json!(count);
                args["filter"] = json!("indexed")
            }
            peer.ask("variables", args, Request::Variables(of, page, reply));
            return;
        }
    }
    // Whoever waits for the answer hears that there is none: the sender is dropped.
    if reply.is_some() {
        return;
    }
    world.events.push(DebugEvent::Variables {
        of,
        page,
        variables: Err("Variables expired".into()),
    })
}
