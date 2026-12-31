use super::super::{Order, Peer, Request, World};
use super::{commands, peer::POINTS_GRACE};
use crate::{api::*, services::wire::Packet};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::Ordering,
        mpsc::{Receiver, sync_channel},
    },
    time::{Duration, Instant},
};

const TICK: Duration = Duration::from_millis(10);
const EXIT_GRACE: Duration = Duration::from_millis(300);

pub(in crate::services::session) fn run(
    launch: &DebugLaunch,
    world: &mut World,
    commands: Receiver<Order>,
) -> Result<DebugStatus, DebugError> {
    world.paths = super::super::Paths::new(&launch.root);
    world.page = launch.page.clone();
    let (tx, rx) = sync_channel(128);
    let root = Peer::open(
        0,
        launch,
        launch.start,
        launch.arguments.clone(),
        world,
        tx.clone(),
    )?;
    let mut peers = BTreeMap::from([(0, root)]);
    let mut retry = vec![];
    let mut sampled = None;
    let mut dead = None;
    loop {
        if world.control.cancel.load(Ordering::Acquire) || world.events.tx.is_closed() {
            break;
        }
        let mut dispatched = 0;
        for order in commands.try_iter().take(32) {
            dispatched += 1;
            commands::dispatch(&mut peers, world, order)
        }
        let packet = rx.try_recv().ok();
        let busy = packet.is_some() || dispatched == 32;
        if let Some(packet) = packet
            && let Some(peer) = peers.get_mut(&packet.peer)
        {
            if let Some(msg) = packet.message {
                peer.receive(world, msg)
            } else {
                peer.closed = true
            }
        }
        super::page::tick(world);
        let now = Instant::now();
        for (start, args, page) in std::mem::take(&mut world.children) {
            retry.push((world.number(), start, args, now, now, page));
        }
        for peer in peers.values_mut() {
            peer.tick(world)
        }
        if peers.get(&0).is_none_or(done) {
            break;
        }
        if (!busy || !retry.is_empty())
            && let Some(adapter) = peers.get_mut(&0).and_then(|p| p.adapter.as_mut())
            && adapter.dead()
            && dead.get_or_insert(now).elapsed() >= EXIT_GRACE
        {
            break;
        }
        if dead.is_none() {
            retry.retain_mut(|(id, start, args, began, due, page)| {
                if *due > now {
                    return true;
                }
                match Peer::open(*id, launch, *start, args.clone(), world, tx.clone()) {
                    Ok(mut child) => {
                        if let Some(url) = page.take() {
                            child.name.clone_from(&url);
                            child.page_url = Some(url);
                        }
                        peers.insert(*id, child);
                    }
                    Err(DebugError::Silent(_)) if began.elapsed() < Duration::from_secs(10) => {
                        *due = now + Duration::from_millis(100);
                        return true;
                    }
                    Err(error) => report(world, error, page.is_some()),
                }
                false
            });
        }
        sample(&mut peers, &mut sampled, now);
        retire(&mut peers, world);
        world.events.flush();
        if !busy {
            let retry_at = retry.iter().map(|r| r.4).min().filter(|_| dead.is_none());
            let deadline = deadline(
                &peers,
                now,
                [
                    world.events.due(),
                    world.candidate.as_ref().map(|(_, at)| *at),
                    retry_at,
                    dead.map(|at| at + EXIT_GRACE),
                ],
            );
            std::thread::park_timeout(deadline.saturating_duration_since(Instant::now()));
        }
    }
    finish(peers, world, &rx)
}

// Readers and UI commands unpark the actor. Only timers and the process liveness
// check need a wakeup when no input arrives.
fn deadline(peers: &BTreeMap<u64, Peer>, now: Instant, timers: [Option<Instant>; 4]) -> Instant {
    let mut due = now + Duration::from_secs(1);
    for peer in peers.values() {
        if let Some(at) = peer.ended {
            due = due.min(at + EXIT_GRACE)
        }
        if let Some(p) = &peer.pause
            && !p.reported
        {
            due = due.min(p.began + EXIT_GRACE)
        }
        if let Some(motion) = &peer.motion {
            due = due.min(motion.asked + POINTS_GRACE)
        }
        for (_, timeout) in peer.pending.values() {
            if let Some(at) = timeout {
                due = due.min(*at)
            }
        }
    }
    for timer in timers.into_iter().flatten() {
        due = due.min(timer)
    }
    due
}

fn done(peer: &Peer) -> bool {
    peer.closed
        || peer.error.is_some()
        || (peer.terminated && peer.exited)
        || peer.ended.is_some_and(|at| at.elapsed() >= EXIT_GRACE)
}

fn report(world: &mut World, error: DebugError, page: bool) {
    if page {
        world.error(
            "The page could not be opened in the browser. Is Chrome or Edge installed?".into(),
        );
        if !matches!(error, DebugError::Refused(_)) {
            return;
        }
    }
    let text = match error {
        DebugError::Lost(text) if text.is_empty() => "Child debugger disconnected".to_owned(),
        DebugError::Lost(text) | DebugError::Spawn(text) | DebugError::Refused(text) => text,
        DebugError::Silent(_) => "Child debugger timed out".into(),
        _ => "Could not start child debugger".into(),
    };
    world.error(text)
}

fn retire(peers: &mut BTreeMap<u64, Peer>, world: &mut World) {
    let gone: Vec<_> = peers
        .values()
        .filter(|p| p.id != 0 && done(p))
        .map(|p| p.id)
        .collect();
    for id in gone {
        if let Some(mut peer) = peers.remove(&id) {
            if let Some(error) = peer.error.take() {
                report(world, error, peer.page_url.is_some())
            } else if peer.closed && peer.ended.is_none() {
                report(world, peer.lost(), peer.page_url.is_some())
            }
        }
        world.names.remove(&id);
        world.threads.remove(&id);
        world.thread_event();
        world.answers.retain(|(peer, _), _| *peer != id);
        for bp in world.points.clone() {
            world.answer(bp.id)
        }
        world.status();
    }
}
fn finish(
    mut peers: BTreeMap<u64, Peer>,
    world: &mut World,
    rx: &Receiver<Packet>,
) -> Result<DebugStatus, DebugError> {
    let canceled = world.control.cancel.load(Ordering::Acquire) || world.events.tx.is_closed();
    let error = peers.get_mut(&0).and_then(|root| {
        if canceled {
            return None;
        }
        root.error
            .take()
            .or_else(|| root.ended.is_none().then(|| root.lost()))
    });
    if !world.control.force.load(Ordering::Acquire) {
        for peer in peers.values_mut() {
            if let Some(adapter) = peer.adapter.as_mut() {
                adapter.remember()
            }
        }
        if canceled {
            shutdown(&mut peers, world, rx, true)
        }
        shutdown(&mut peers, world, rx, false);
        hear_out(&mut peers, world, rx);
    }
    if let Some(error) = error {
        return Err(error);
    }
    Ok(DebugStatus::Ended {
        code: peers.get(&0).and_then(|p| p.code),
    })
}

fn shutdown(
    peers: &mut BTreeMap<u64, Peer>,
    world: &mut World,
    rx: &Receiver<Packet>,
    terminate: bool,
) {
    let mut waiting = BTreeMap::new();
    for p in peers
        .values_mut()
        .filter(|p| !p.closed && !p.caps.is_null())
    {
        let launch = p.start == StartKind::Launch;
        if terminate {
            if launch && p.caps["supportsTerminateRequest"] == true && p.ended.is_none() {
                waiting.insert(p.id, p.ask("terminate", json!({}), Request::Terminate));
            }
        } else {
            waiting.insert(
                p.id,
                p.ask(
                    "disconnect",
                    json!({"terminateDebuggee":launch}),
                    Request::Disconnect,
                ),
            );
        }
    }
    let start = Instant::now();
    let mut hopeless = None;
    while !waiting.is_empty()
        && start.elapsed() < Duration::from_secs(2)
        && !world.control.force.load(Ordering::Acquire)
    {
        let family = peers.len() > 1;
        let silent = |id| {
            peers
                .get(id)
                .is_none_or(|p| may_be_silent(p, family, terminate))
        };
        if waiting.keys().all(silent)
            && hopeless.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(300)
        {
            break;
        }
        if let Ok(packet) = rx.recv_timeout(TICK)
            && let Some(peer) = peers.get_mut(&packet.peer)
        {
            let Some(msg) = packet.message else {
                peer.closed = true;
                waiting.remove(&packet.peer);
                continue;
            };
            if msg["type"] == "response"
                && msg["request_seq"]
                    .as_u64()
                    .is_some_and(|seq| waiting.get(&peer.id) == Some(&seq))
            {
                if !terminate || msg["success"] == false {
                    waiting.remove(&peer.id);
                }
            } else if matches!(msg["event"].as_str(), Some("exited" | "terminated")) {
                peer.end(&msg);
                if terminate {
                    waiting.remove(&peer.id);
                }
            } else if msg["event"] == "output" {
                super::inspection::output(peer, world, &msg["body"])
            } else if msg["type"] == "request" {
                peer.link.answer(&msg, false)
            }
        }
    }
}

/// The last words of a program that prints where the adapter does come another way than the adapter's
/// answers, and may come after them.
fn hear_out(peers: &mut BTreeMap<u64, Peer>, world: &mut World, rx: &Receiver<Packet>) {
    let lends = |peer: &Peer| {
        let adapter = peer.adapter.as_ref();
        adapter.is_some_and(|it| it.lent.load(Ordering::Acquire))
    };
    // LLDB's doesn't end, and doesn't close its output, while it may be asked for something else.
    for peer in peers.values().filter(|peer| lends(peer)) {
        peer.link.hang_up();
    }
    let start = Instant::now();
    while start.elapsed() < EXIT_GRACE {
        // Asked before the inbox: then nothing comes into an empty one any more.
        let mut adapters = peers.values().filter(|peer| lends(peer));
        let drained = adapters.all(|peer| peer.adapter.as_ref().is_none_or(|it| it.drained()));
        match rx.try_recv() {
            Ok(packet) => {
                if let Some(peer) = peers.get_mut(&packet.peer)
                    && let Some(msg) = packet.message
                    && msg["event"] == "output"
                {
                    super::inspection::output(peer, world, &msg["body"])
                }
            }
            Err(_) if drained => return,
            Err(_) => std::thread::park_timeout(TICK),
        }
    }
}

/// Whether there may be nobody left to answer. js-debug says nothing in a connection whose program
/// has ended or hasn't shown a thread yet, and in the parent of the programs, which runs none itself.
fn may_be_silent(peer: &Peer, family: bool, terminate: bool) -> bool {
    let unseen = peer.start == StartKind::Launch && peer.threads.is_empty();
    peer.ended.is_some() || family && peer.id == 0 || unseen && !terminate
}

fn sample(peers: &mut BTreeMap<u64, Peer>, sampled: &mut Option<Instant>, now: Instant) {
    // One system snapshot serves all adapters, including children with separate stdio.
    if sampled.is_none_or(|at: Instant| at.elapsed() >= Duration::from_secs(1))
        && peers
            .values()
            .any(|p| p.running || p.launched || p.pause.is_some() || p.process_seen)
        || sampled.is_none() && peers.len() > 1
    {
        let list = flux_platform::process::list();
        for adapter in peers.values_mut().filter_map(|p| p.adapter.as_mut()) {
            if !adapter.dead() {
                adapter
                    .saved
                    .extend(super::adapter::from_snapshot(adapter.child.id(), &list));
            }
        }
        *sampled = Some(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_session_sleeps_a_second_unless_a_timer_is_due() {
        let now = Instant::now();
        let idle = BTreeMap::new();
        assert_eq!(
            deadline(&idle, now, [None; 4]),
            now + Duration::from_secs(1)
        );
        let batch = now + Duration::from_millis(50);
        assert_eq!(deadline(&idle, now, [Some(batch), None, None, None]), batch);
    }
}
