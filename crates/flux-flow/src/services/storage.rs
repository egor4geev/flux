//! Persistent storage for `flux-flow` (ADR-042, ADR-045):
//!
//! - `<dir>/flows/<flow_id>.json`: declarative workflow graphs (atomic write via temp + rename).
//! - `<dir>/project-groups.json`: project groups and routing rules.
//! - `<dir>/flow-runs.jsonl`: sanitized run history (14-day retention, <= 200-char summaries,
//!   never containing chat or comment bodies).
//! - `<dir>/flow-state.bin` (+ `flow-state.key`, `flow-state.lock`): ChaCha20-Poly1305 encrypted
//!   vault holding approval drafts, paused event queue, offline digest, dedup IDs, cooldown/streak
//!   counters, and kill-switch state. Uses the same security model as `flux_plugin::secrets`
//!   (ADR-042): random 96-bit nonce per write, header as AAD, 0600 unix permissions, DPAPI on
//!   Windows, `file.lock()`, atomic rename, and `.unreadable-<unix>` side-stepping on corruption.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom as _, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::event::{ApprovalSummary, RunId, RunLogEntry, TriggerEvent, safe_summary};
use crate::guards::{DedupStore, GuardTracker};
use crate::model::{
    EdgeId, FLOW_SCHEMA_VERSION, Flow, FlowId, NodeId, ProjectGroup, WorkKind, is_safe_identifier,
};
use crate::queue::{DigestEntry, PausedQueue};
use crate::security::RunSecurityContext;

/// Retention period for `flow-runs.jsonl` (14 days, ADR-045).
pub const RUN_LOG_RETENTION_SECS: u64 = 14 * 24 * 3600;

/// Encrypted vault file header: format magic (`FLUXFLW`) + format version (`1`).
const VAULT_MAGIC: &[u8] = b"FLUXFLW";
const VAULT_HEADER: [u8; 8] = *b"FLUXFLW\x01";

const VAULT_BIN: &str = "flow-state.bin";
const VAULT_KEY: &str = "flow-state.key";
const VAULT_LOCK: &str = "flow-state.lock";
const VAULT_NEW: &str = "flow-state.bin.new";
const FLOWS_DIR: &str = "flows";
const GROUPS_FILE: &str = "project-groups.json";
const RUN_LOG_FILE: &str = "flow-runs.jsonl";

const KEY_LEN: usize = 32;
type Key = [u8; KEY_LEN];

/// Checkpoint of a run paused while waiting for human approval (persisted inside `flow-state.bin`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingApproval {
    pub summary: ApprovalSummary,
    pub context_key: String,
    pub work_kind: WorkKind,
    pub selected_agent: Option<String>,
    pub security: RunSecurityContext,
    pub variables: Value,
    pub path: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub step_durations_ms: Vec<(NodeId, u64)>,
    pub started_at_unix: u64,
    pub event_id: String,
    pub event_label: String,
    /// Remaining sibling fan-out nodes queued when the run paused for approval.
    #[serde(default)]
    pub pending_nodes: Vec<NodeId>,
    /// Active project/worktree directory resolved before approval pause.
    #[serde(default)]
    pub resolved_project: Option<PathBuf>,
    /// Temporary worktrees `(repo_root, worktree_path, cleanup_on_finish)` kept alive until terminal finish.
    #[serde(default)]
    pub active_worktrees: Vec<(PathBuf, PathBuf, bool)>,
    /// True once an executed step in this run read or wrote a target in `flow.private_targets`.
    #[serde(default)]
    pub touched_private_target: bool,
    pub resume_point: ApprovalResumePoint,
}

/// Record of a currently executing run saved inside encrypted `flow-state.bin` so a crash mid-run
/// moves the interrupted event into the digest on next startup instead of losing it to dedup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InFlightRun {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub trigger_node_id: NodeId,
    pub coalesce_key: String,
    pub started_at_unix: u64,
    pub event: TriggerEvent,
}

/// Where execution continues once a [`PendingApproval`] is resolved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApprovalResumePoint {
    /// Continue after an explicit `Approval` node via `"approved"` or `"rejected"`.
    ApprovalNode { node_id: NodeId },
    /// Execute a paused `PluginAction` node after approval (applying edited text to `draft_field`).
    PluginActionNode {
        node_id: NodeId,
        plugin_id: String,
        tool_name: String,
        rendered_arguments: Value,
        draft_field: Option<String>,
        output_port: String,
    },
}

/// Complete persisted runtime state stored inside encrypted `flow-state.bin`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PersistedFlowState {
    #[serde(default)]
    pub pending_approvals: Vec<PendingApproval>,
    #[serde(default)]
    pub paused_queue: PausedQueue,
    #[serde(default)]
    pub digest: Vec<DigestEntry>,
    #[serde(default)]
    pub dedup: DedupStore,
    #[serde(default)]
    pub guards: GuardTracker,
    #[serde(default)]
    pub in_flight: Vec<InFlightRun>,
    #[serde(default)]
    pub kill_switch: bool,
    #[serde(default)]
    pub next_seq: u64,
}

/// Manages all persistent files of `flux-flow` inside a profile directory.
pub struct FlowStorage {
    dir: PathBuf,
    vault_lock: Mutex<u64>,
    log_lock: Mutex<()>,
}

impl FlowStorage {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            vault_lock: Mutex::new(0),
            log_lock: Mutex::new(()),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn flows_dir(&self) -> PathBuf {
        self.dir.join(FLOWS_DIR)
    }

    pub fn groups_path(&self) -> PathBuf {
        self.dir.join(GROUPS_FILE)
    }

    pub fn run_log_path(&self) -> PathBuf {
        self.dir.join(RUN_LOG_FILE)
    }

    pub fn vault_path(&self) -> PathBuf {
        self.dir.join(VAULT_BIN)
    }

    /// Loads every valid `flows/*.json` file. Malformed files are logged and skipped instead of
    /// crashing startup.
    pub fn load_flows(&self) -> Result<BTreeMap<FlowId, Flow>, String> {
        let dir = self.flows_dir();
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(err) => return Err(format!("{}: {err}", dir.display())),
        };

        let mut flows = BTreeMap::new();
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(b) => b,
                Err(err) => {
                    log::warn!("Skipping unreadable flow {}: {err}", path.display());
                    continue;
                }
            };
            let flow: Flow = match serde_json::from_slice(&bytes) {
                Ok(flow) => flow,
                Err(err) => {
                    log::warn!("Skipping malformed flow {}: {err}", path.display());
                    continue;
                }
            };
            if flow.schema_version > FLOW_SCHEMA_VERSION {
                log::warn!(
                    "Skipping flow {} saved by newer Flux schema version {} (supported: {})",
                    path.display(),
                    flow.schema_version,
                    FLOW_SCHEMA_VERSION
                );
                continue;
            }
            if let Err(errors) = flow.validate() {
                log::warn!(
                    "Skipping invalid flow {} ({}): {}",
                    flow.id,
                    path.display(),
                    errors
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                );
                continue;
            }
            flows.insert(flow.id.clone(), flow);
        }
        Ok(flows)
    }

    /// Validates and atomically writes `flows/<id>.json`.
    pub fn save_flow(&self, flow: &Flow) -> Result<(), String> {
        flow.validate().map_err(|errs| {
            errs.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        if !is_safe_identifier(flow.id.as_str()) {
            return Err(format!("invalid flow id '{}'", flow.id));
        }
        let dir = self.flows_dir();
        ensure_private_dir(&self.dir)?;
        ensure_private_dir(&dir)?;
        let path = dir.join(format!("{}.json", flow.id.as_str()));
        let json = serde_json::to_vec_pretty(flow).map_err(|err| err.to_string())?;
        write_atomic(&path, &json, false)
    }

    /// Deletes `flows/<id>.json` if it exists.
    pub fn delete_flow(&self, id: &FlowId) -> Result<(), String> {
        if !is_safe_identifier(id.as_str()) {
            return Err(format!("invalid flow id '{id}'"));
        }
        let path = self.flows_dir().join(format!("{}.json", id.as_str()));
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(format!("{}: {err}", path.display())),
        }
    }

    /// Loads `project-groups.json` (empty list if absent).
    pub fn load_project_groups(&self) -> Result<Vec<ProjectGroup>, String> {
        let path = self.groups_path();
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(format!("{}: {err}", path.display())),
        };
        serde_json::from_slice(&bytes).map_err(|err| format!("{}: {err}", path.display()))
    }

    /// Atomically writes `project-groups.json`.
    pub fn save_project_groups(&self, groups: &[ProjectGroup]) -> Result<(), String> {
        ensure_private_dir(&self.dir)?;
        let json = serde_json::to_vec_pretty(groups).map_err(|err| err.to_string())?;
        write_atomic(&self.groups_path(), &json, false)
    }

    /// Appends a sanitized [`RunLogEntry`] to `flow-runs.jsonl`.
    pub fn append_run_log(&self, entry: &RunLogEntry) -> Result<(), String> {
        let _guard = self.log_lock.lock().unwrap_or_else(PoisonError::into_inner);
        ensure_private_dir(&self.dir)?;
        let mut sanitized = entry.clone();
        sanitized.summary = safe_summary(&sanitized.summary);
        let mut line = serde_json::to_string(&sanitized).map_err(|err| err.to_string())?;
        line.push('\n');
        let path = self.run_log_path();
        let mut file = private_open_options()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        file.write_all(line.as_bytes())
            .map_err(|err| format!("{}: {err}", path.display()))?;
        Ok(())
    }

    /// Reads valid entries from `flow-runs.jsonl`, newest last, ignoring corrupted lines.
    pub fn read_run_log(&self, max_entries: usize) -> Result<Vec<RunLogEntry>, String> {
        let _guard = self.log_lock.lock().unwrap_or_else(PoisonError::into_inner);
        let path = self.run_log_path();
        let file = match File::open(&path) {
            Ok(f) => f,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(format!("{}: {err}", path.display())),
        };
        let reader = BufReader::new(file);
        let mut entries = Vec::new();
        for line in reader.lines() {
            let Ok(line) = line else { continue };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(entry) = serde_json::from_str::<RunLogEntry>(trimmed) {
                entries.push(entry);
            }
        }
        if max_entries > 0 && entries.len() > max_entries {
            let start = entries.len() - max_entries;
            entries.drain(..start);
        }
        Ok(entries)
    }

    /// Removes `flow-runs.jsonl` entries older than 14 days relative to `now_unix`.
    pub fn prune_run_log(&self, now_unix: u64) -> Result<usize, String> {
        let _guard = self.log_lock.lock().unwrap_or_else(PoisonError::into_inner);
        let path = self.run_log_path();
        let file = match File::open(&path) {
            Ok(f) => f,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(format!("{}: {err}", path.display())),
        };
        let cutoff = now_unix.saturating_sub(RUN_LOG_RETENTION_SECS);
        let reader = BufReader::new(file);
        let mut kept = Vec::new();
        let mut removed = 0usize;
        for line in reader.lines() {
            let Ok(line) = line else { continue };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            match serde_json::from_str::<RunLogEntry>(trimmed) {
                Ok(entry) if entry.finished_at_unix >= cutoff => kept.push(trimmed.to_string()),
                _ => removed += 1,
            }
        }
        if removed == 0 {
            return Ok(0);
        }
        let mut out = String::new();
        for line in kept {
            out.push_str(&line);
            out.push('\n');
        }
        write_atomic(&path, out.as_bytes(), true)?;
        Ok(removed)
    }

    /// Loads encrypted state from `flow-state.bin` (default empty state if absent).
    /// Damaged files are moved aside as `flow-state.bin.unreadable-<unix>` and never overwritten.
    /// Files written by a newer format version return `Err` without being touched.
    pub fn load_state(&self) -> Result<PersistedFlowState, String> {
        let _mem_guard = self
            .vault_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let _file_lock = self.lock_vault()?;
        let path = self.vault_path();
        let mut bytes = Vec::new();
        match File::open(&path) {
            Ok(mut file) => {
                file.read_to_end(&mut bytes)
                    .map_err(|err| format!("{}: {err}", path.display()))?;
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return Ok(PersistedFlowState::default());
            }
            Err(err) => return Err(format!("{}: {err}", path.display())),
        }

        match self.open_vault(&bytes) {
            Ok(state) => Ok(state),
            Err(Unreadable::Damaged(why)) => {
                let aside = self.put_aside(VAULT_BIN)?;
                log::warn!(
                    "Encrypted flow state can't be read ({why}): put aside as {}; starting fresh",
                    aside.display()
                );
                Ok(PersistedFlowState::default())
            }
            Err(Unreadable::Error(err)) => Err(err),
        }
    }

    /// Seals and atomically saves `state` into `flow-state.bin` using ChaCha20-Poly1305.
    pub fn save_state(&self, state: &PersistedFlowState) -> Result<(), String> {
        let mut last_gen = self
            .vault_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.write_vault_locked(state)?;
        *last_gen = last_gen.saturating_add(1);
        Ok(())
    }

    /// Monotonically ordered save: skips writing if `generation <= last_written_generation` so a
    /// slower thread's older snapshot can NEVER overwrite a newer state on disk.
    pub fn save_state_if_newer(
        &self,
        state: &PersistedFlowState,
        generation: u64,
    ) -> Result<bool, String> {
        let mut last_gen = self
            .vault_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if generation <= *last_gen {
            return Ok(false);
        }
        self.write_vault_locked(state)?;
        *last_gen = generation;
        Ok(true)
    }

    fn write_vault_locked(&self, state: &PersistedFlowState) -> Result<(), String> {
        let _file_lock = self.lock_vault()?;
        let key = self.key_or_new()?;
        let mut sealed = serde_json::to_vec(state).map_err(|err| err.to_string())?;
        let mut nonce = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| "No random numbers for flow state nonce")?;
        cipher(&key)
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(VAULT_HEADER),
                &mut sealed,
            )
            .map_err(|_| "Couldn't encrypt flow state")?;

        let new_path = self.dir.join(VAULT_NEW);
        let _ = fs::remove_file(&new_path);
        let written = private_open_options()
            .write(true)
            .create_new(true)
            .open(&new_path)
            .and_then(|mut file| {
                file.write_all(&VAULT_HEADER)?;
                file.write_all(&nonce)?;
                file.write_all(&sealed)?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&new_path, self.vault_path()));
        written.map_err(|err| {
            let _ = fs::remove_file(&new_path);
            format!("{}: {err}", self.vault_path().display())
        })
    }

    fn lock_vault(&self) -> Result<File, String> {
        ensure_private_dir(&self.dir)?;
        let path = self.dir.join(VAULT_LOCK);
        let file = private_open_options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        file.lock()
            .map_err(|err| format!("{}: {err}", path.display()))?;
        Ok(file)
    }

    fn open_vault(&self, bytes: &[u8]) -> Result<PersistedFlowState, Unreadable> {
        let damaged = |why: &str| Unreadable::Damaged(why.to_string());
        let rest = bytes
            .strip_prefix(VAULT_MAGIC)
            .ok_or_else(|| damaged("not a flow state file"))?;
        let (&version, sealed) = rest.split_first().ok_or_else(|| damaged("cut short"))?;
        if version > VAULT_HEADER[VAULT_MAGIC.len()] {
            return Err(Unreadable::Error(
                "The flow state file was saved by a newer Flux".into(),
            ));
        }
        if version != VAULT_HEADER[VAULT_MAGIC.len()] || sealed.len() < NONCE_LEN {
            return Err(damaged("unknown format"));
        }
        let key = self
            .key()
            .map_err(Unreadable::Error)?
            .ok_or_else(|| damaged("its key is missing"))?;
        let (nonce, sealed) = sealed.split_at(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| damaged("cut short"))?;
        let mut sealed = sealed.to_vec();
        let json = cipher(&key)
            .open_in_place(nonce, Aad::from(VAULT_HEADER), &mut sealed)
            .map_err(|_| damaged("another key, or damaged"))?;
        serde_json::from_slice(json).map_err(|err| damaged(&err.to_string()))
    }

    fn key(&self) -> Result<Option<Key>, String> {
        let path = self.dir.join(VAULT_KEY);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("{}: {err}", path.display())),
        };
        if let Some(key) = key_file::decode(bytes) {
            return Ok(Some(key));
        }
        let aside = self.put_aside(VAULT_KEY)?;
        log::warn!(
            "Flow state encryption key is damaged: put aside as {}",
            aside.display()
        );
        Ok(None)
    }

    fn key_or_new(&self) -> Result<Key, String> {
        if let Some(key) = self.key()? {
            return Ok(key);
        }
        let mut key = [0u8; KEY_LEN];
        SystemRandom::new()
            .fill(&mut key)
            .map_err(|_| "No random numbers for flow state key")?;
        let path = self.dir.join(VAULT_KEY);
        let sealed = key_file::encode(&key).ok_or("The system can't protect the flow state key")?;
        let created = private_open_options()
            .write(true)
            .create_new(true)
            .open(&path);
        match created {
            Ok(mut file) => {
                file.write_all(&sealed)
                    .and_then(|()| file.sync_all())
                    .map_err(|err| format!("{}: {err}", path.display()))?;
                Ok(key)
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => self
                .key()?
                .ok_or_else(|| format!("{}: can't be read", path.display())),
            Err(err) => Err(format!("{}: {err}", path.display())),
        }
    }

    fn put_aside(&self, name: &str) -> Result<PathBuf, String> {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let aside = (0..100)
            .map(|n| match n {
                0 => self.dir.join(format!("{name}.unreadable-{time}")),
                n => self.dir.join(format!("{name}.unreadable-{time}-{n}")),
            })
            .find(|path| !path.exists())
            .ok_or_else(|| format!("{name} can't be read nor put aside"))?;
        fs::rename(self.dir.join(name), &aside)
            .map_err(|err| format!("{name} can't be read nor put aside: {err}"))?;
        Ok(aside)
    }
}

enum Unreadable {
    Damaged(String),
    Error(String),
}

fn cipher(key: &Key) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("32-byte key"))
}

fn ensure_private_dir(path: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(path)
        .map_err(|err| format!("{}: {err}", path.display()))
}

fn private_open_options() -> OpenOptions {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn write_atomic(path: &Path, bytes: &[u8], private_mode: bool) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{}: missing parent directory", path.display()))?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("{}: invalid file name", path.display()))?;
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{name}.tmp-{}-{seq}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let mut opts = if private_mode {
        private_open_options()
    } else {
        OpenOptions::new()
    };
    let written = opts
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, path));
    written.map_err(|err| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {err}", path.display())
    })
}

#[cfg(not(windows))]
mod key_file {
    use super::Key;

    pub fn encode(key: &Key) -> Option<Vec<u8>> {
        Some(key.to_vec())
    }

    pub fn decode(bytes: Vec<u8>) -> Option<Key> {
        bytes.try_into().ok()
    }
}

#[cfg(windows)]
mod key_file {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    use super::Key;

    const ENTROPY: &[u8] = b"Flux flow encrypted state key";

    pub fn encode(key: &Key) -> Option<Vec<u8>> {
        let mut sealed = CRYPT_INTEGER_BLOB::default();
        // SAFETY: input blobs point to live slices DPAPI only reads; DPAPI allocates `sealed`.
        let done = unsafe {
            CryptProtectData(
                &blob(key),
                std::ptr::null(),
                &blob(ENTROPY),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut sealed,
            )
        };
        (done != 0).then(|| take(sealed))
    }

    pub fn decode(bytes: Vec<u8>) -> Option<Key> {
        let mut plain = CRYPT_INTEGER_BLOB::default();
        // SAFETY: same as `encode`.
        let done = unsafe {
            CryptUnprotectData(
                &blob(&bytes),
                std::ptr::null_mut(),
                &blob(ENTROPY),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut plain,
            )
        };
        if done == 0 {
            return None;
        }
        let mut plain = take(plain);
        let key = plain.as_slice().try_into().ok();
        plain.fill(0);
        key
    }

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr().cast_mut(),
        }
    }

    fn take(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: on success DPAPI returns `cbData` bytes at `pbData` allocated with `LocalAlloc`.
        unsafe {
            let bytes = std::slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec();
            LocalFree(blob.pbData.cast());
            bytes
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::event::{ApprovalSummary, RunId, RunStatus};
    use crate::model::{FLOW_SCHEMA_VERSION, Flow, FlowScope};

    use super::*;

    #[test]
    fn encrypted_vault_roundtrip_hides_plaintext_and_handles_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let storage = FlowStorage::new(dir.path().to_path_buf());

        let secret_msg = "SUPER_PRIVATE_TELEGRAM_DRAFT_987654321";
        let mut state = PersistedFlowState {
            kill_switch: true,
            ..PersistedFlowState::default()
        };
        state.pending_approvals.push(PendingApproval {
            summary: ApprovalSummary {
                private: false,
                plugin_id: None,
                approval_id: "appr-1".into(),
                run_id: RunId::new("run-1"),
                flow_id: FlowId::from("tg"),
                node_id: NodeId::from("n1"),
                title: "Reply".into(),
                channel: "Telegram".into(),
                target: Some("chat-1".into()),
                draft_text: secret_msg.into(),
                allow_edit: true,
                tainted: false,
                reason: "node".into(),
                created_at_unix: 1000,
                expires_at_unix: None,
                agent_id: Some("gemini".into()),
            },
            context_key: "chat-1".into(),
            work_kind: WorkKind::Chat,
            selected_agent: Some("gemini".into()),
            security: RunSecurityContext::from_event(
                crate::event::EventSource::OtherPerson,
                Some("flux.fluxgram".into()),
                Some("chat-1".into()),
                false,
            ),
            variables: json!({ "draft": secret_msg }),
            path: vec![NodeId::from("n1")],
            edges: Vec::new(),
            step_durations_ms: Vec::new(),
            started_at_unix: 1000,
            event_id: "ev-1".into(),
            event_label: "chat-1".into(),
            pending_nodes: Vec::new(),
            resolved_project: None,
            active_worktrees: Vec::new(),
            touched_private_target: false,
            resume_point: ApprovalResumePoint::ApprovalNode {
                node_id: NodeId::from("n1"),
            },
        });

        storage.save_state(&state).unwrap();

        // Raw bytes on disk must NOT contain the draft text in plaintext!
        let raw = fs::read(storage.vault_path()).unwrap();
        assert!(raw.starts_with(&VAULT_HEADER));
        assert!(
            !raw.windows(secret_msg.len())
                .any(|w| w == secret_msg.as_bytes()),
            "vault leaked plaintext onto disk"
        );

        let loaded = storage.load_state().unwrap();
        assert_eq!(loaded, state);

        // Corrupt ciphertext -> moved aside as `.unreadable-*` and starts fresh without panicking.
        let mut corrupted = raw.clone();
        let last = corrupted.len() - 1;
        corrupted[last] ^= 0xff;
        fs::write(storage.vault_path(), &corrupted).unwrap();
        let recovered = storage.load_state().unwrap();
        assert_eq!(recovered, PersistedFlowState::default());
        let aside_exists = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("flow-state.bin.unreadable-")
            });
        assert!(aside_exists);

        // Newer format version -> returns Err and does NOT destroy the file.
        let mut newer = raw;
        newer[VAULT_MAGIC.len()] = 99;
        fs::write(storage.vault_path(), &newer).unwrap();
        assert!(storage.load_state().is_err());
        assert!(storage.vault_path().exists());
    }

    #[test]
    fn run_log_prunes_older_than_14_days_and_caps_summary() {
        let dir = tempfile::tempdir().unwrap();
        let storage = FlowStorage::new(dir.path().to_path_buf());

        let old = RunLogEntry {
            private: false,
            run_id: RunId::new("r-old"),
            flow_id: FlowId::from("tg"),
            event_id: "e1".into(),
            started_at_unix: 100,
            finished_at_unix: 110,
            status: RunStatus::Completed,
            path: vec![NodeId::from("t1")],
            edges: Vec::new(),
            step_durations_ms: vec![(NodeId::from("t1"), 5)],
            summary: "Очень длинная выжимка ".repeat(30),
            agent_id: None,
            session_id: None,
            agent_steps: Vec::new(),
        };
        let fresh_ts = 100 + RUN_LOG_RETENTION_SECS + 500;
        let fresh = RunLogEntry {
            private: false,
            run_id: RunId::new("r-fresh"),
            flow_id: FlowId::from("tg"),
            event_id: "e2".into(),
            started_at_unix: fresh_ts - 10,
            finished_at_unix: fresh_ts,
            status: RunStatus::Completed,
            path: vec![NodeId::from("t1")],
            edges: Vec::new(),
            step_durations_ms: vec![(NodeId::from("t1"), 7)],
            summary: "Fresh run".into(),
            agent_id: None,
            session_id: None,
            agent_steps: Vec::new(),
        };

        storage.append_run_log(&old).unwrap();
        storage.append_run_log(&fresh).unwrap();

        let all = storage.read_run_log(100).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all[0].summary.chars().count() <= 200);

        let pruned = storage.prune_run_log(fresh_ts).unwrap();
        assert_eq!(pruned, 1);
        let remaining = storage.read_run_log(100).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].run_id, RunId::new("r-fresh"));
    }

    #[test]
    fn saves_and_loads_flows_and_project_groups() {
        let dir = tempfile::tempdir().unwrap();
        let storage = FlowStorage::new(dir.path().to_path_buf());
        let flow = Flow {
            private: false,
            private_targets: Vec::new(),
            schema_version: FLOW_SCHEMA_VERSION,
            id: FlowId::from("demo"),
            name: "Demo".into(),
            description: String::new(),
            enabled: false,
            full_autonomy_confirmed: false,
            full_autonomy_hash: None,
            scope: FlowScope::Global,
            nodes: Vec::new(),
            edges: Vec::new(),
            zones: Vec::new(),
            metadata: Default::default(),
            extra: BTreeMap::new(),
        };
        storage.save_flow(&flow).unwrap();
        let loaded = storage.load_flows().unwrap();
        assert_eq!(loaded.get(&FlowId::from("demo")), Some(&flow));
        storage.delete_flow(&FlowId::from("demo")).unwrap();
        assert!(storage.load_flows().unwrap().is_empty());
    }
}
