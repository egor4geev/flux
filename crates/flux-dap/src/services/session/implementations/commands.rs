use super::super::{Peer, Request, World};
use super::points;
use crate::api::*;
use serde_json::json;
use std::collections::BTreeMap;

pub(in crate::services::session) fn dispatch(
    peers: &mut BTreeMap<u64, Peer>,
    world: &mut World,
    command: DebugCommand,
) {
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
        DebugCommand::Variables { of, page } => variables(peers, world, of, page),
        DebugCommand::Scopes(frame) => {
            for peer in peers.values_mut() {
                if let Some((_, raw)) = peer.frames.get(&frame) {
                    peer.ask("scopes", json!({"frameId":raw}), Request::Scopes(frame));
                    return;
                }
            }
        }
        DebugCommand::Evaluate {
            request,
            expression,
            frame,
            context,
        } => {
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
        DebugCommand::Frames { thread, .. }
        | DebugCommand::Step(thread, _)
        | DebugCommand::Pause(thread)
        | DebugCommand::Continue(thread) => {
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
                    let verb = motion(command);
                    let request = if verb == "pause" {
                        Request::Pause
                    } else {
                        Request::Resume(raw, peer.revision)
                    };
                    peer.ask(verb, json!({"threadId":raw}), request);
                    return;
                }
            }
        }
        DebugCommand::Stop => {}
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
        DebugCommand::Pause(_) => "pause",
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
) {
    for peer in peers.values_mut() {
        if let Some((_, raw)) = peer.variables.get(&of) {
            let mut args = json!({"variablesReference":raw});
            if let Some((from, count)) = page {
                args["start"] = json!(from);
                args["count"] = json!(count);
                args["filter"] = json!("indexed")
            }
            peer.ask("variables", args, Request::Variables(of, page));
            return;
        }
    }
    world.events.push(DebugEvent::Variables {
        of,
        page,
        variables: Err("Variables expired".into()),
    })
}
