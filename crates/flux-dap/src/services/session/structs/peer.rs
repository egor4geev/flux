use super::super::{Adapter, Pause, Points, Request};
use crate::{api::*, services::wire::Link};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    time::Instant,
};
pub(in crate::services::session) struct Peer {
    pub(in crate::services::session) id: u64,
    pub(in crate::services::session) link: Link,
    pub(in crate::services::session) adapter: Option<Adapter>,
    pub(in crate::services::session) start: StartKind,
    pub(in crate::services::session) args: Value,
    pub(in crate::services::session) name: String,
    pub(in crate::services::session) caps: Value,
    pub(in crate::services::session) ready: bool,
    pub(in crate::services::session) configured: bool,
    pub(in crate::services::session) launched: bool,
    pub(in crate::services::session) running: bool,
    pub(in crate::services::session) pending: BTreeMap<u64, (Request, Option<Instant>)>,
    pub(in crate::services::session) points: Points,
    /// How the program goes on, and which of its threads: told to, but not sent yet.
    pub(in crate::services::session) motion: Option<(&'static str, i64)>,
    pub(in crate::services::session) threads: BTreeMap<i64, DebugThread>,
    pub(in crate::services::session) frames: HashMap<FrameId, (ThreadId, i64)>,
    pub(in crate::services::session) variables: HashMap<VariablesRef, (Option<ThreadId>, i64)>,
    pub(in crate::services::session) output_refs: std::collections::VecDeque<VariablesRef>,
    pub(in crate::services::session) pause: Option<Pause>,
    pub(in crate::services::session) revision: u64,
    pub(in crate::services::session) latest_threads: u64,
    pub(in crate::services::session) ended: Option<Instant>,
    pub(in crate::services::session) code: Option<i32>,
    pub(in crate::services::session) closed: bool,
    pub(in crate::services::session) error: Option<DebugError>,
    pub(in crate::services::session) url_text: String,
    pub(in crate::services::session) group: usize,
    pub(in crate::services::session) partial: bool,
    pub(in crate::services::session) terminated: bool,
    pub(in crate::services::session) exited: bool,
    pub(in crate::services::session) process_seen: bool,
    pub(in crate::services::session) page_url: Option<String>,
}
