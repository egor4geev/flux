use super::super::{Peer, Points, Request, World};
use crate::{api::*, services::wire};
use serde_json::{Value, json};
use std::collections::HashMap;

/// js-debug hasn't loaded the file yet: a name of a message, where the text of it should be.
const PROVISIONAL: &str = "breakpoint.provisionalBreakpoint";

pub(in crate::services::session) fn sync(peer: &mut Peer, world: &mut World) {
    let mut groups = HashMap::<_, Vec<_>>::new();
    for bp in world.points.iter().filter(|bp| bp.enabled) {
        groups
            .entry(world.paths.outgoing(&bp.path))
            .or_default()
            .push(bp.clone())
    }
    for file in peer.points.sent.keys() {
        groups.entry(file.clone()).or_default();
    }
    let caps = wire::capabilities(&peer.caps);
    for (file, bps) in groups {
        if peer.points.sent.get(&file) == Some(&bps) {
            continue;
        }
        if let Some(old) = peer.points.sent.remove(&file) {
            for bp in old {
                world.answers.remove(&(peer.id, bp.id));
                peer.points.ids.retain(|_, ids| {
                    ids.retain(|id| *id != bp.id);
                    !ids.is_empty()
                });
            }
        }
        if !bps.is_empty() {
            peer.points.sent.insert(file.clone(), bps.clone());
        }
        let mut sent = vec![];
        let mut specs = vec![];
        for bp in bps {
            if let Err(message) = spec(&bp, &caps).map(|value| specs.push(value)) {
                world.answers.insert(
                    (peer.id, bp.id),
                    BreakpointAnswer {
                        message: Some(message.into()),
                        ..Default::default()
                    },
                );
                world.answer(bp.id);
            } else {
                sent.push(bp)
            }
        }
        let args = json!({"source":{"path":file.to_string_lossy()},"breakpoints":specs});
        let seq = peer.ask("setBreakpoints", args, Request::Points(file.clone(), sent));
        peer.points.latest.insert(file, seq);
    }
}

fn spec(bp: &Breakpoint, caps: &Capabilities) -> Result<Value, &'static str> {
    let mut item = json!({"line":bp.line.saturating_add(1)});
    for (key, value, allowed, error) in [
        (
            "condition",
            &bp.details.condition,
            caps.conditions,
            "Conditional breakpoints are unsupported",
        ),
        (
            "hitCondition",
            &bp.details.hits,
            caps.hits,
            "Hit counts are unsupported",
        ),
        (
            "logMessage",
            &bp.details.message,
            caps.messages,
            "Logpoints are unsupported",
        ),
    ] {
        if let Some(text) = value {
            if !allowed {
                return Err(error);
            }
            item[key] = json!(text)
        }
    }
    Ok(item)
}

impl Points {
    pub(in crate::services::session) fn response(
        &mut self,
        world: &mut World,
        peer: u64,
        sent: Vec<Breakpoint>,
        body: &Value,
        error: Option<String>,
    ) {
        for (i, bp) in sent.into_iter().enumerate() {
            let item = &body["breakpoints"][i];
            if let Some(key) = item["id"].as_i64() {
                self.ids.entry(key).or_default().push(bp.id)
            }
            let mut answer = answer(item, bp.line);
            if error.is_some() {
                answer.message = error.clone()
            }
            world.answers.insert((peer, bp.id), answer);
            world.answer(bp.id);
        }
    }
    pub(in crate::services::session) fn changed(&self, world: &mut World, peer: u64, body: &Value) {
        let item = &body["breakpoint"];
        if let Some(key) = item["id"].as_i64()
            && let Some(ids) = self.ids.get(&key)
        {
            for id in ids {
                if let Some(bp) = world.points.iter().find(|bp| bp.id == *id) {
                    let mut value = answer(item, bp.line);
                    if body["reason"] == "removed" {
                        value.verified = false
                    }
                    world.answers.insert((peer, *id), value);
                    world.answer(*id);
                }
            }
        }
    }
    /// The program has stopped at the breakpoints with these numbers of the adapter: they are set,
    /// whatever was said before. An adapter that joins a program may never say it otherwise.
    pub(in crate::services::session) fn hit(
        &self,
        world: &mut World,
        peer: u64,
        numbers: &[Value],
    ) -> Vec<BreakpointId> {
        let own = |number: &Value| self.ids.get(&number.as_i64()?);
        let hit: Vec<_> = numbers.iter().filter_map(own).flatten().copied().collect();
        for id in &hit {
            // It may have been taken away a moment ago.
            if !world.points.iter().any(|point| point.id == *id) {
                continue;
            }
            let answer = world.answers.entry((peer, *id)).or_default();
            if !answer.verified {
                answer.verified = true;
                answer.message = None;
                world.answer(*id);
            }
        }
        hit
    }
}
fn answer(item: &Value, line: usize) -> BreakpointAnswer {
    BreakpointAnswer {
        verified: item["verified"] == true,
        line: item["line"]
            .as_u64()
            .map(|n| n.saturating_sub(1) as usize)
            .filter(|n| *n != line),
        message: wire::optional(&item["message"]).filter(|text| text != PROVISIONAL),
    }
}
