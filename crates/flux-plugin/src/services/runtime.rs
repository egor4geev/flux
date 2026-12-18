//! A running plugin. Each instance has its own thread with its wasmtime store: the window posts
//! calls to it ([`Instance::run_command`], [`Instance::send_event`]) and never waits for them; the
//! plugin's calls that need the window come back as [`PluginMessage`]s to the window's channel.
//! A call that needs an answer from the window (the text of a document) blocks the plugin's
//! thread until the window replies — never the other way round, so a plugin can't freeze Flux.
//!
//! A trap (a panic in the plugin), a call longer than [`CALL_LIMIT`] or more memory than
//! [`MEMORY_LIMIT`] stops the instance: [`MessageKind::Stopped`] says why, and the window offers
//! to restart it. The limit is on the plugin's own time: what a call waits for inside the API (a
//! response, a program, the window — `HostState::waited`) is given back by the epoch's callback.
//! Components are compiled by Cranelift once and cached in `paths::cache_dir()`. A component built
//! for an older API (0.2, 0.3 and 0.4, 0.5) is linked and called through its own bindings
//! ([`crate::compat`]); the manifest's `api` must name the version the component imports.
//!
//! The sandbox is WASI 0.2: the project root (as the manifest's `project` permission says), the
//! folders outside the project its `folders` permission lists and the plugin's data folder, each at
//! its real absolute path; stdout and stderr go to the plugin's log. A plugin with access to the
//! project is restarted (`deactivate`, `activate`) when the window's project root changes: its
//! sandbox is opened on the root.
//!
//! The API's background work — a started request, the plugin's server, a started program, a timer
//! — tells the plugin about itself with events posted straight into its queue ([`EventSender`]),
//! not through the window. Waiting inside a call (for a response, a program, the window) doesn't
//! count toward the time limit.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value};
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimitsBuilder, Trap, UpdateDeadline};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

use crate::api::bindings::Plugin;
use crate::api::events::Event;
use crate::api::types::CommandContext;
use crate::host::{HostState, LogSignal, LogStream};
use crate::log::{Level, PluginLog};
use crate::manifest::{FolderAccess, ProjectAccess};
use crate::registry::PluginEntry;

pub use crate::api::{
    EditorCall, EditorReply, HostCall, InstanceConfig, InstanceRole, MessageKind, PluginMessage,
    WindowCall, WindowReply,
};

/// The longest one call into a plugin may take; then the plugin is stopped.
pub const CALL_LIMIT: Duration = Duration::from_secs(10);
/// The most memory a plugin may take.
pub const MEMORY_LIMIT: usize = 512 << 20;

/// How often the engine's epoch advances: the precision of the time limit.
const TICK: Duration = Duration::from_millis(10);

/// A running plugin. Dropping it stops the plugin like [`Instance::stop`].
pub struct Instance {
    id: Arc<str>,
    calls: Sender<Call>,
    /// Set when the instance is stopped: a search in progress gives up.
    cancel: Arc<AtomicBool>,
    /// Disconnected when the plugin's thread has ended ([`Instance::stop_and_wait`]).
    ended: std::sync::Mutex<Receiver<()>>,
}

/// A call posted to the plugin's thread.
enum Call {
    Command(String, CommandContext),
    Event(Box<Event>),
    Settings(Map<String, Value>),
    Root(Option<PathBuf>),
    Stop,
}

impl Instance {
    /// Starts the plugin's thread: compiles the component (or takes it from the cache),
    /// instantiates it and calls `activate`. Then [`MessageKind::Started`] comes, or
    /// [`MessageKind::Stopped`] if it couldn't.
    pub fn start(config: InstanceConfig) -> Instance {
        let id: Arc<str> = config.entry.id().into();
        let (calls, inbox) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let messages = config.messages.clone();
        let events = EventSender(calls.clone());
        let (alive, ended) = mpsc::channel::<()>();
        let name = match config.role {
            InstanceRole::Window(_) => format!("plugin {id}"),
            InstanceRole::Service => format!("plugin {id} service"),
        };
        let spawned = std::thread::Builder::new().name(name).spawn({
            let cancel = cancel.clone();
            move || {
                run(config, inbox, events, cancel);
                drop(alive);
            }
        });
        if let Err(err) = spawned {
            let _ = messages.unbounded_send(PluginMessage {
                plugin: id.clone(),
                kind: MessageKind::Stopped {
                    error: format!("Couldn't start a thread: {err}"),
                    details: String::new(),
                },
            });
        }
        Instance {
            id,
            calls,
            cancel,
            ended: std::sync::Mutex::new(ended),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Runs one of the plugin's commands: from where, and what it acts on.
    pub fn run_command(&self, command: &str, context: CommandContext) {
        let _ = self.calls.send(Call::Command(command.to_string(), context));
    }

    /// Delivers an event. Bursts of `editor-changed` and `selection-changed` of one document
    /// waiting in the queue are coalesced into one.
    pub fn send_event(&self, event: Event) {
        let _ = self.calls.send(Call::Event(Box::new(event)));
    }

    /// New values of the plugin's settings; the window sends `settings-changed` after them.
    pub fn set_settings(&self, settings: Map<String, Value>) {
        let _ = self.calls.send(Call::Settings(settings));
    }

    /// The window's project root changed; the window sends `project-changed` after it.
    pub fn set_project_root(&self, root: Option<PathBuf>) {
        let _ = self.calls.send(Call::Root(root));
    }

    /// Calls `deactivate` after the calls already queued, and ends the thread. From now on the
    /// window hears nothing from the instance: the calls it still makes (in `deactivate`, say)
    /// are dropped, and a stale `Started` or `Stopped` never comes — a new instance of the same
    /// plugin can start right away.
    pub fn stop(self) {}

    /// Stops the instance as [`Instance::stop`] does and waits up to `timeout` for `deactivate`
    /// to return and the thread to end (Flux quits: a service closes its connections and
    /// databases); true when it has.
    pub fn stop_and_wait(self, timeout: Duration) -> bool {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.calls.send(Call::Stop);
        let ended = self.ended.lock().unwrap();
        matches!(
            ended.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Disconnected)
        )
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.calls.send(Call::Stop);
    }
}

/// Posts events into a plugin's own queue: the API's background work (a started request, the
/// plugin's server, a started program, a timer) tells the plugin about itself without the window.
/// Coalescing applies as to the window's events. False once the plugin's thread is gone.
#[derive(Clone)]
pub(crate) struct EventSender(Sender<Call>);

impl EventSender {
    pub fn send(&self, event: Event) -> bool {
        self.0.send(Call::Event(Box::new(event))).is_ok()
    }
}

// --- The engine ---

/// The engine and the linker every instance shares.
struct Shared {
    engine: Engine,
    linker: Linker<State>,
}

static SHARED: OnceLock<Result<Shared, String>> = OnceLock::new();

fn shared() -> Result<&'static Shared, String> {
    SHARED
        .get_or_init(|| {
            let engine = Engine::new(&config()).map_err(|err| format!("{err:#}"))?;
            let mut linker = Linker::new(&engine);
            wasmtime_wasi::p2::add_to_linker_sync(&mut linker).map_err(|err| format!("{err:#}"))?;
            Plugin::add_to_linker::<State, HasSelf<State>>(&mut linker, |state| state)
                .map_err(|err| format!("{err:#}"))?;
            // Plugins built for an older API: its names, answered by the same code.
            crate::compat::add_to_linker(&mut linker).map_err(|err| format!("{err:#}"))?;
            // The clock of the time limit: deadlines are counted in ticks of the epoch. The engine
            // lives as long as the process, and so does its clock.
            let ticker = engine.clone();
            std::thread::Builder::new()
                .name("plugin epoch".into())
                .spawn(move || {
                    loop {
                        ticker.increment_epoch();
                        std::thread::sleep(TICK);
                    }
                })
                .map_err(|err| err.to_string())?;
            Ok(Shared { engine, linker })
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The process's engine, for tests of what it loads.
#[cfg(test)]
pub(crate) fn engine() -> &'static Engine {
    &shared().unwrap().engine
}

/// The settings of the process's engine, and of the short-lived engines that compile for it
/// ([`crate::compiled`]): the same, or what one compiles doesn't load into the other.
pub(crate) fn config() -> Config {
    let mut config = Config::new();
    config.epoch_interruption(true);
    config
}

/// The time limit of one call: [`CALL_LIMIT`], or `FLUX_PLUGIN_CALL_LIMIT_MS` (UI scenarios).
pub(crate) fn call_limit(plugin: &str) -> Duration {
    static FROM_ENV: OnceLock<Option<Duration>> = OnceLock::new();
    #[cfg(test)]
    if let Some(limit) = test_limits().lock().unwrap().get(plugin) {
        return *limit;
    }
    let _ = plugin;
    FROM_ENV
        .get_or_init(|| {
            std::env::var("FLUX_PLUGIN_CALL_LIMIT_MS")
                .ok()?
                .parse()
                .ok()
                .map(Duration::from_millis)
        })
        .unwrap_or(CALL_LIMIT)
}

/// Shorter limits of some plugins, by id, for tests.
#[cfg(test)]
pub(crate) fn test_limits() -> &'static std::sync::Mutex<std::collections::HashMap<String, Duration>>
{
    static LIMITS: OnceLock<std::sync::Mutex<std::collections::HashMap<String, Duration>>> =
        OnceLock::new();
    LIMITS.get_or_init(Default::default)
}

// --- The plugin's thread ---

/// The data of a plugin's store: the WASI context and what the API's functions need.
pub(crate) struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    /// The limits, counting the memory for the report.
    limits: crate::memory::CountingLimits,
    /// The store in the memory report's registry; leaves with the store.
    _memory: crate::memory::Registration,
    /// The clock of the call in progress.
    clock: CallClock,
    pub(crate) host: HostState,
}

/// When the call in progress began, and its limit: the call's own time is the time since then
/// less what it waited for inside the API (`HostState::waited`).
struct CallClock {
    started: Instant,
    limit: Duration,
}

impl CallClock {
    fn new(plugin: &str) -> Self {
        CallClock {
            started: Instant::now(),
            limit: call_limit(plugin),
        }
    }
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

/// Why the plugin stopped: a line and the whole story.
struct Stop {
    error: String,
    details: String,
}

impl Stop {
    fn new(error: impl Into<String>, details: impl Into<String>) -> Self {
        Stop {
            error: error.into(),
            details: details.into(),
        }
    }
}

/// The body of the plugin's thread: start, then the calls one by one until `Stop`.
fn run(
    config: InstanceConfig,
    inbox: Receiver<Call>,
    events: EventSender,
    cancel: Arc<AtomicBool>,
) {
    let id: Arc<str> = config.entry.id().into();
    let messages = config.messages.clone();
    let log = config.log.clone();
    let stopping = cancel.clone();
    // A plugin with a service (API 0.5): the instance takes messages from the moment it starts,
    // and leaves when the thread ends.
    let membership = config
        .entry
        .manifest
        .service
        .then(|| crate::model::services::join(&id, config.role, &events));
    // Once the window has let the instance go, it hears nothing more from it.
    let send = |kind| {
        if !stopping.load(Ordering::Relaxed) {
            let _ = messages.unbounded_send(PluginMessage {
                plugin: id.clone(),
                kind,
            });
        }
    };
    let mut runner = match Runner::start(config, events, cancel) {
        Ok(runner) => runner,
        Err(stop) => {
            log.write(Level::Error, &format!("Couldn't start: {}", stop.error));
            send(MessageKind::Stopped {
                error: stop.error,
                details: stop.details,
            });
            return;
        }
    };
    send(MessageKind::Started);
    if let Some(membership) = &membership {
        membership.started();
    }
    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            match inbox.recv() {
                Ok(call) => enqueue(&mut queue, call),
                // The instance is gone without `Stop` (it can't be, `Drop` sends it).
                Err(_) => break,
            }
        }
        while let Ok(call) = inbox.try_recv() {
            enqueue(&mut queue, call);
        }
        let Some(call) = queue.pop_front() else {
            continue;
        };
        let result = match call {
            Call::Command(command, context) => {
                runner.call(|plugin, store| plugin.run_command(store, &command, &context))
            }
            Call::Event(event) => {
                runner.store.data_mut().host.track(&event);
                runner.call(|plugin, store| plugin.on_event(store, &event))
            }
            Call::Settings(settings) => {
                runner.store.data_mut().host.settings = settings;
                Ok(())
            }
            Call::Root(root) => runner.set_root(root).map(|restarted| {
                if restarted {
                    send(MessageKind::Started);
                    if let Some(membership) = &membership {
                        membership.restarted();
                    }
                }
            }),
            Call::Stop => break,
        };
        if let Err(stop) = result {
            log.write(Level::Error, &format!("Stopped: {}", stop.error));
            // The service leaves before anyone hears it stopped: a message sent after that
            // fails instead of going to a queue nobody reads.
            drop(membership);
            send(MessageKind::Stopped {
                error: stop.error,
                details: stop.details,
            });
            return;
        }
    }
    runner.deactivate();
}

/// Puts a call into the queue; a document's `editor-changed` or `selection-changed`, or a timer's
/// tick, already waiting there makes a new one unnecessary; a picker's query waiting there is
/// replaced by the newer one (the plugin searches for what the user typed last), and so is a
/// Claude message's text (API 0.6: each one is the whole text so far).
fn enqueue(queue: &mut VecDeque<Call>, call: Call) {
    let waiting = |event: &Event| {
        queue.iter().any(|queued| match queued {
            Call::Event(queued) => queued.as_ref() == event,
            _ => false,
        })
    };
    if let Call::Event(boxed) = &call {
        if matches!(
            boxed.as_ref(),
            Event::EditorChanged(_)
                | Event::SelectionChanged(_)
                | Event::Timer(_)
                | Event::AgentsChanged
                | Event::FlowsChanged
        ) && waiting(boxed)
        {
            return;
        }
        if matches!(boxed.as_ref(), Event::TriggersChanged(_)) {
            let older = queue.iter_mut().find(|queued| {
                matches!(queued, Call::Event(queued)
                    if matches!(queued.as_ref(), Event::TriggersChanged(_)))
            });
            if let Some(older) = older {
                *older = call;
                return;
            }
        }
        if let Event::AgentText(text) = boxed.as_ref() {
            let older = queue.iter_mut().find(|queued| {
                matches!(queued, Call::Event(queued)
                    if matches!(queued.as_ref(), Event::AgentText(queued)
                        if queued.session == text.session && queued.message == text.message))
            });
            if let Some(older) = older {
                *older = call;
                return;
            }
        }
        if let Event::PickerQuery((picker, _)) = boxed.as_ref() {
            let older = queue.iter_mut().find(|queued| {
                matches!(queued, Call::Event(queued)
                    if matches!(queued.as_ref(), Event::PickerQuery((queued, _)) if queued == picker))
            });
            if let Some(older) = older {
                *older = call;
                return;
            }
        }
    }
    queue.push_back(call);
}

/// The exports of a plugin's component, by the API version it was built for.
enum Exports {
    Current(Plugin),
    /// Built for 0.2: called through its bindings, with the values converted
    /// ([`crate::compat`]).
    V0_2(crate::compat::bindings::Plugin),
    /// Built for 0.3 or 0.4 ([`crate::compat::v03`]).
    V0_3(crate::compat::v03::bindings::Plugin),
    /// Built for 0.5 ([`crate::compat::v05`]).
    V0_5(crate::compat::v05::bindings::Plugin),
    /// Built for 0.6 ([`crate::compat::v06`]).
    V0_6(crate::compat::v06::bindings::Plugin),
    /// Built for 0.7 ([`crate::compat::v07`]).
    V0_7(crate::compat::v07::bindings::Plugin),
    /// Built for 0.8 ([`crate::compat::v08`]).
    V0_8(crate::compat::v08::bindings::Plugin),
    /// Built for 0.9 ([`crate::compat::v09`]).
    V0_9(crate::compat::v09::bindings::Plugin),
    V0_10(crate::compat::v010::bindings::Plugin),
}

impl Exports {
    fn activate(&self, store: &mut Store<State>) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_activate(store),
            Exports::V0_2(plugin) => plugin.call_activate(store),
            Exports::V0_3(plugin) => plugin.call_activate(store),
            Exports::V0_5(plugin) => plugin.call_activate(store),
            Exports::V0_6(plugin) => plugin.call_activate(store),
            Exports::V0_7(plugin) => plugin.call_activate(store),
            Exports::V0_8(plugin) => plugin.call_activate(store),
            Exports::V0_9(plugin) => plugin.call_activate(store),
            Exports::V0_10(plugin) => plugin.call_activate(store),
        }
    }

    fn deactivate(&self, store: &mut Store<State>) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_deactivate(store),
            Exports::V0_2(plugin) => plugin.call_deactivate(store),
            Exports::V0_3(plugin) => plugin.call_deactivate(store),
            Exports::V0_5(plugin) => plugin.call_deactivate(store),
            Exports::V0_6(plugin) => plugin.call_deactivate(store),
            Exports::V0_7(plugin) => plugin.call_deactivate(store),
            Exports::V0_8(plugin) => plugin.call_deactivate(store),
            Exports::V0_9(plugin) => plugin.call_deactivate(store),
            Exports::V0_10(plugin) => plugin.call_deactivate(store),
        }
    }

    fn run_command(
        &self,
        store: &mut Store<State>,
        command: &str,
        context: &CommandContext,
    ) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_2(plugin) => {
                plugin.call_run_command(store, command, &crate::compat::command_context(context))
            }
            Exports::V0_3(plugin) => plugin.call_run_command(
                store,
                command,
                &crate::compat::v03::command_context(context),
            ),
            // 0.6 through 0.11 kept 0.5's context: the same type.
            Exports::V0_5(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_6(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_7(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_8(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_9(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_10(plugin) => plugin.call_run_command(store, command, context),
        }
    }

    fn on_event(&self, store: &mut Store<State>, event: &Event) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_on_event(store, event),
            Exports::V0_2(plugin) => match crate::compat::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.3+ event: the plugin can't have asked for it.
                None => Ok(()),
            },
            Exports::V0_3(plugin) => match crate::compat::v03::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.5+ event: the plugin can't have asked for it.
                None => Ok(()),
            },
            Exports::V0_5(plugin) => match crate::compat::v05::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.6+ event: the plugin can't have asked for it.
                None => Ok(()),
            },
            Exports::V0_6(plugin) => match crate::compat::v06::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.7+ event: a 0.6 plugin doesn't know it.
                None => Ok(()),
            },
            Exports::V0_7(plugin) => match crate::compat::v07::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.8 automation event: a 0.7 plugin doesn't know it.
                None => Ok(()),
            },
            Exports::V0_8(plugin) => match crate::compat::v010::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                None => Ok(()),
            },
            Exports::V0_9(plugin) => match crate::compat::v010::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                None => Ok(()),
            },
            Exports::V0_10(plugin) => match crate::compat::v010::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                None => Ok(()),
            },
        }
    }
}

/// The plugin's store and instance; without code — neither, and calls do nothing.
struct Runner {
    store: Store<State>,
    plugin: Option<Exports>,
    /// Shared with the plugin's other instances ([`crate::compiled::component`]).
    component: Option<Arc<Component>>,
    config: Arc<RunnerConfig>,
    stdout: LogStream,
    stderr: LogStream,
    signal: Arc<LogSignal>,
}

/// What a store is made from: kept to make a new one when the project root changes.
struct RunnerConfig {
    entry: Arc<PluginEntry>,
    role: InstanceRole,
    language: String,
    messages: UnboundedSender<PluginMessage>,
    events: EventSender,
    log: PluginLog,
    cancel: Arc<AtomicBool>,
}

impl Runner {
    fn start(
        config: InstanceConfig,
        events: EventSender,
        cancel: Arc<AtomicBool>,
    ) -> Result<Runner, Stop> {
        let id: Arc<str> = config.entry.id().into();
        let signal = Arc::new(LogSignal::new(id.clone(), config.messages.clone()));
        let stdout = LogStream::new(Level::Info, config.log.clone(), signal.clone());
        let stderr = LogStream::new(Level::Warn, config.log.clone(), signal.clone());
        let runner_config = Arc::new(RunnerConfig {
            entry: config.entry.clone(),
            role: config.role,
            language: config.language,
            messages: config.messages,
            events,
            log: config.log,
            cancel,
        });
        let component = match &runner_config.entry.manifest.wasm {
            None => None,
            Some(wasm) => {
                let bytes = runner_config.entry.wasm().ok_or_else(|| {
                    Stop::new(format!("The component {wasm} is missing"), String::new())
                })?;
                let shared = shared().map_err(|err| Stop::new("Plugins can't run", err))?;
                let component =
                    crate::compiled::component(&shared.engine, &bytes, &runner_config.log)
                        .map_err(|err| Stop::new(first_line(&err), format!("{err:?}")))?;
                Some(component)
            }
        };
        let store = new_store(
            &runner_config,
            component
                .as_ref()
                .map(crate::compiled::code_of)
                .unwrap_or_default(),
            config.project_root,
            config.settings,
            &stdout,
            &stderr,
            &signal,
        )?;
        let mut runner = Runner {
            store,
            plugin: None,
            component,
            config: runner_config,
            stdout,
            stderr,
            signal,
        };
        runner.instantiate()?;
        Ok(runner)
    }

    /// Instantiates the component in the store — through the bindings of the API version the
    /// manifest names, which must be the one the component was built for — and calls `activate`.
    fn instantiate(&mut self) -> Result<(), Stop> {
        let Some(component) = &self.component else {
            return Ok(());
        };
        let shared = shared().map_err(|err| Stop::new("Plugins can't run", err))?;
        let api = self.config.entry.manifest.api.as_str();
        if !crate::supports_api(api) {
            return Err(Stop::new(
                format!(
                    "Built for plugin API {api}; this Flux runs {}",
                    crate::SUPPORTED_API_VERSIONS.join(", ")
                ),
                String::new(),
            ));
        }
        if let Some(built) = crate::compat::built_for(component, &shared.engine)
            && built != crate::wit_version(api)
        {
            return Err(Stop::new(
                format!(
                    "The component is built for plugin API {built}, but flux-plugin.toml says \
                     api = \"{api}\""
                ),
                String::new(),
            ));
        }
        start_clock(&mut self.store, self.config.entry.id());
        let plugin = match crate::wit_version(api) {
            crate::compat::API => crate::compat::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_2),
            crate::compat::v03::API => crate::compat::v03::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_3),
            crate::compat::v05::API => crate::compat::v05::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_5),
            crate::compat::v06::API => crate::compat::v06::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_6),
            crate::compat::v07::API => crate::compat::v07::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_7),
            crate::compat::v08::API => crate::compat::v08::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_8),
            crate::compat::v09::API => crate::compat::v09::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_9),
            crate::compat::v010::API => crate::compat::v010::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_10),
            _ => Plugin::instantiate(&mut self.store, component, &shared.linker)
                .map(Exports::Current),
        };
        let plugin = plugin.map_err(|err| self.stop(&err, "Couldn't load"))?;
        self.plugin = Some(plugin);
        self.call(|plugin, store| plugin.activate(store))
    }

    /// Calls an export within the time limit; a trap ends the plugin.
    fn call(
        &mut self,
        f: impl FnOnce(&Exports, &mut Store<State>) -> wasmtime::Result<()>,
    ) -> Result<(), Stop> {
        let Some(plugin) = &self.plugin else {
            return Ok(());
        };
        self.stderr.clear_recent();
        start_clock(&mut self.store, self.config.entry.id());
        let result = f(plugin, &mut self.store);
        self.stdout.flush_partial();
        self.stderr.flush_partial();
        self.signal.flush();
        result.map_err(|err| self.stop(&err, ""))
    }

    /// Why a call failed, in words: the time limit, the memory limit, a panic, a trap.
    fn stop(&self, err: &wasmtime::Error, context: &str) -> Stop {
        let output = self.stderr.recent();
        let panic = panic_message(&output);
        let out_of_memory = output
            .iter()
            .any(|line| line.contains("memory allocation of"));
        let error = match err.downcast_ref::<Trap>() {
            Some(Trap::Interrupt) => format!(
                "took longer than {}",
                seconds(call_limit(self.config.entry.id()))
            ),
            _ if out_of_memory => format!("ran out of memory ({} MB)", MEMORY_LIMIT >> 20),
            _ if panic.is_some() => format!("panicked: {}", panic.unwrap_or_default()),
            Some(trap) => trap.to_string(),
            None => first_line(err),
        };
        let error = if context.is_empty() {
            error
        } else {
            format!("{context}: {error}")
        };
        let mut details = format!("{err:?}");
        if !output.is_empty() {
            details.push_str("\n\nOutput:\n");
            details.push_str(&output.join("\n"));
        }
        Stop { error, details }
    }

    /// A new project root. A plugin with access to the project gets a new sandbox: it is
    /// deactivated and activated again in a new store (true).
    fn set_root(&mut self, root: Option<PathBuf>) -> Result<bool, Stop> {
        let host = &mut self.store.data_mut().host;
        if host.root == root {
            return Ok(false);
        }
        host.root = root.clone();
        if self.config.entry.manifest.permissions.project == ProjectAccess::None
            || self.component.is_none()
        {
            return Ok(false);
        }
        let settings = host.settings.clone();
        self.deactivate();
        self.store = new_store(
            &self.config,
            self.component
                .as_ref()
                .map(crate::compiled::code_of)
                .unwrap_or_default(),
            root,
            settings,
            &self.stdout,
            &self.stderr,
            &self.signal,
        )?;
        self.plugin = None;
        self.instantiate().map(|()| true)
    }

    /// Calls `deactivate`; a failure there is only logged: the plugin is going anyway.
    fn deactivate(&mut self) {
        if self.plugin.is_none() {
            return;
        }
        if let Err(stop) = self.call(|plugin, store| plugin.deactivate(store)) {
            self.config
                .log
                .write(Level::Warn, &format!("deactivate failed: {}", stop.error));
        }
        self.plugin = None;
    }
}

/// A store with the sandbox: the project root and the folders outside it as the permissions say,
/// the plugin's data folder, stdout and stderr into the log; no environment, arguments or network
/// (the API makes requests and runs programs, as the permissions say).
fn new_store(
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
fn start_clock(store: &mut Store<State>, plugin: &str) {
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

/// "10 s", "300 ms".
fn seconds(duration: Duration) -> String {
    if duration < Duration::from_secs(1) {
        format!("{} ms", duration.as_millis())
    } else if duration.subsec_millis() == 0 {
        format!("{} s", duration.as_secs())
    } else {
        format!("{:.1} s", duration.as_secs_f64())
    }
}

fn first_line(err: &wasmtime::Error) -> String {
    err.to_string()
        .lines()
        .next()
        .unwrap_or("unknown error")
        .to_string()
}

/// The message of a Rust panic from its output: the lines between "… panicked at …:" and the
/// `RUST_BACKTRACE` note.
fn panic_message(output: &[String]) -> Option<String> {
    let start = output
        .iter()
        .rposition(|line| line.contains(" panicked at "))?;
    let message: Vec<&str> = output[start + 1..]
        .iter()
        .map(|line| line.trim())
        .take_while(|line| !line.starts_with("note: "))
        .filter(|line| !line.is_empty())
        .collect();
    (!message.is_empty()).then(|| message.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_messages() {
        let output: Vec<String> = [
            "thread '<unnamed>' panicked at src/lib.rs:28:17:",
            "index out of bounds: the len is 0 but the index is 3",
            "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            panic_message(&output).as_deref(),
            Some("index out of bounds: the len is 0 but the index is 3")
        );
        assert_eq!(panic_message(&["just output".to_string()]), None);
    }

    #[test]
    fn coalesces_bursts_of_one_document() {
        let mut queue = VecDeque::new();
        enqueue(&mut queue, Call::Event(Box::new(Event::EditorChanged(1))));
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::SelectionChanged(1))),
        );
        enqueue(&mut queue, Call::Event(Box::new(Event::EditorChanged(1))));
        enqueue(&mut queue, Call::Event(Box::new(Event::EditorChanged(2))));
        enqueue(&mut queue, Call::Event(Box::new(Event::SettingsChanged)));
        enqueue(&mut queue, Call::Event(Box::new(Event::SettingsChanged)));
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(7))));
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(7))));
        assert_eq!(queue.len(), 6);
    }

    #[test]
    fn limits_in_words() {
        assert_eq!(seconds(Duration::from_secs(10)), "10 s");
        assert_eq!(seconds(Duration::from_millis(300)), "300 ms");
        assert_eq!(seconds(Duration::from_millis(1500)), "1.5 s");
    }

    fn events(queue: &VecDeque<Call>) -> Vec<Event> {
        queue
            .iter()
            .filter_map(|call| match call {
                Call::Event(event) => Some((**event).clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_pickers_newer_query_replaces_the_waiting_one() {
        let mut queue = VecDeque::new();
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((1, "t".into())))),
        );
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(9))));
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((2, "x".into())))),
        );
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((1, "tr".into())))),
        );
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(9))));
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((1, "tra".into())))),
        );
        assert_eq!(
            events(&queue),
            vec![
                Event::PickerQuery((1, "tra".into())),
                Event::Timer(9),
                Event::PickerQuery((2, "x".into())),
            ]
        );
    }
}
