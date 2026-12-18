//! A plugin's store: the linker, the sandbox, the clock that stops a call past its limit.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value};
use wasmtime::component::ResourceTable;
use wasmtime::{Store, StoreLimitsBuilder, UpdateDeadline};
use wasmtime_wasi::{FsPerms, WasiCtxBuilder};

use crate::api::InstanceRole;
use crate::host::{HostState, LogSignal, LogStream};
use crate::log::Level;
use crate::manifest::{FolderAccess, ProjectAccess};
use crate::services::runtime::{CallClock, MEMORY_LIMIT, RunnerConfig, State, Stop, shared};

/// How often the engine's epoch advances: the precision of the time limit.
pub(in crate::services::runtime) const TICK: Duration = Duration::from_millis(10);

/// A store with the sandbox: the project root and the folders outside it as the permissions say,
/// the plugin's data folder, stdout and stderr into the log; no environment, arguments or network
/// (the API makes requests and runs programs, as the permissions say).
pub(in crate::services::runtime) fn new_store(
    config: &RunnerConfig,
    code: crate::memory::Code,
    root: Option<PathBuf>,
    settings: Map<String, Value>,
    stdout: &LogStream,
    stderr: &LogStream,
    signal: &Arc<LogSignal>,
) -> Result<Store<State>, Stop> {
    let shared = shared().map_err(|err| Stop::new("Plugins can't run", err))?;
    let id = config.entry.id();
    let data_dir = crate::paths::data_dir(id);
    std::fs::create_dir_all(&data_dir).map_err(|err| {
        Stop::new(
            format!("Couldn't create the plugin's folder: {err}"),
            data_dir.display().to_string(),
        )
    })?;
    let mut wasi = WasiCtxBuilder::new();
    // Files are read on the plugin's own thread: no thread pool is needed.
    wasi.allow_blocking_current_thread(true);
    wasi.stdout(stdout.clone()).stderr(stderr.clone());
    let access = match config.entry.manifest.permissions.project {
        ProjectAccess::None => None,
        ProjectAccess::Read => Some(FsPerms::ReadOnly),
        ProjectAccess::Write => Some(FsPerms::ReadWrite),
    };
    // A project folder that can't be opened (removed meanwhile) leaves the plugin without it,
    // not stopped.
    if let (Some(perms), Some(root)) = (access, &root)
        && let Err(err) = wasi.preopened_dir(root, root.to_string_lossy(), perms)
    {
        config.log.write(
            Level::Warn,
            &format!("Couldn't open the project {}: {err}", root.display()),
        );
    }
    // The folders outside the project, each at its real path; one that isn't there (yet) is left
    // out, not a reason to stop.
    let home = flux_platform::paths::home().unwrap_or_default();
    for folder in &config.entry.manifest.permissions.folders {
        let path = folder.resolve(&home);
        let perms = match folder.access {
            FolderAccess::Read => FsPerms::ReadOnly,
            FolderAccess::Write => FsPerms::ReadWrite,
        };
        let opened = if path.is_absolute() && path.is_dir() {
            wasi.preopened_dir(&path, path.to_string_lossy(), perms)
                .map_err(|err| err.to_string())
        } else {
            Err("there's no such folder".to_string())
        };
        if let Err(err) = opened {
            config.log.write(
                Level::Warn,
                &format!("Couldn't open the folder {}: {err}", folder.path),
            );
        }
    }
    wasi.preopened_dir(&data_dir, data_dir.to_string_lossy(), FsPerms::ReadWrite)
        .map_err(|err| Stop::new(format!("Couldn't open the plugin's folder: {err}"), ""))?;
    let host = HostState {
        id: id.into(),
        entry: config.entry.clone(),
        role: config.role,
        language: config.language.clone(),
        root,
        settings,
        messages: config.messages.clone(),
        log: config.log.clone(),
        signal: signal.clone(),
        next_id: match config.role {
            InstanceRole::Window(_) => 0,
            InstanceRole::Service => crate::host::SERVICE_IDS,
        },
        storage: None,
        data_dir,
        cancel: config.cancel.clone(),
        events: config.events.clone(),
        waited: Duration::ZERO,
        requests: Default::default(),
        server: Default::default(),
        processes: Default::default(),
        timers: Default::default(),
        tool_calls: Default::default(),
        helpers: Default::default(),
        watching: None,
        task_source: config.entry.manifest.task_source.then(|| {
            crate::host::tasks::join(id, &config.entry.manifest.name, config.role, &config.events)
        }),
        watching_automations: None,
        _trigger_listener: (!config.entry.manifest.triggers.is_empty()
            && (!config.entry.manifest.service || config.role == InstanceRole::Service))
            .then(|| crate::automation::listen_triggers(id, config.role, &config.events)),
        offered_targets: None,
    };
    // A plugin that runs programs needs the login shell's environment: it is read in the
    // background now rather than when the first program starts.
    if !config.entry.manifest.permissions.processes.is_empty() {
        host.processes.prepare_environment();
    }
    let usage = Arc::new(crate::memory::Usage::default());
    let registration = crate::memory::Registration::new(
        id.into(),
        config.entry.manifest.name.clone(),
        config.role,
        code,
        usage.clone(),
        host.processes.pids(),
    );
    let state = State {
        wasi: wasi.build(),
        table: ResourceTable::new(),
        limits: crate::memory::CountingLimits::new(
            StoreLimitsBuilder::new().memory_size(MEMORY_LIMIT).build(),
            usage,
        ),
        _memory: registration,
        clock: CallClock::new(id),
        host,
    };
    let mut store = Store::new(&shared.engine, state);
    store.limiter(|state| &mut state.limits);
    // The deadline comes when the call's whole limit has passed; what the call waited for inside
    // the API (a response, a program, the window) is given back, and only its own time stops it.
    store.epoch_deadline_callback(|store| {
        let state = store.data();
        let own = state
            .clock
            .started
            .elapsed()
            .saturating_sub(state.host.waited);
        Ok(match state.clock.limit.checked_sub(own) {
            Some(left) if !left.is_zero() => UpdateDeadline::Continue(ticks(left)),
            _ => UpdateDeadline::Interrupt,
        })
    });
    Ok(store)
}

/// A call into the plugin begins: its clock starts, it hasn't waited yet, and the deadline is the
/// whole limit away (the epoch's callback moves it by what the call waits).
pub(in crate::services::runtime) fn start_clock(store: &mut Store<State>, plugin: &str) {
    let clock = CallClock::new(plugin);
    let ticks = ticks(clock.limit);
    let state = store.data_mut();
    state.clock = clock;
    state.host.waited = Duration::ZERO;
    store.set_epoch_deadline(ticks);
}

/// A duration in ticks of the epoch, at least one.
fn ticks(duration: Duration) -> u64 {
    (duration.as_millis() / TICK.as_millis()).max(1) as u64
}
