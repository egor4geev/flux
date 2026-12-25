use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wasmtime::{Store, Trap};

use crate::api::InstanceConfig;
use crate::api::bindings::Plugin;
use crate::host::{LogSignal, LogStream};
use crate::log::Level;
use crate::manifest::ProjectAccess;
use crate::services::runtime::{
    EventSender, Exports, MEMORY_LIMIT, Runner, RunnerConfig, State, Stop, call_limit, first_line,
    new_store, panic_message, seconds, shared, start_clock,
};

impl Runner {
    pub(in crate::services::runtime) fn start(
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
            crate::compat::v011::API => crate::compat::v011::bindings::Plugin::instantiate(
                &mut self.store,
                component,
                &shared.linker,
            )
            .map(Exports::V0_11),
            _ => Plugin::instantiate(&mut self.store, component, &shared.linker)
                .map(Exports::Current),
        };
        let plugin = plugin.map_err(|err| self.stop(&err, "Couldn't load"))?;
        self.plugin = Some(plugin);
        self.call(|plugin, store| plugin.activate(store))
    }

    /// Calls an export within the time limit; a trap ends the plugin.
    pub(in crate::services::runtime) fn call(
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
    pub(in crate::services::runtime) fn set_root(
        &mut self,
        root: Option<PathBuf>,
    ) -> Result<bool, Stop> {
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
    pub(in crate::services::runtime) fn deactivate(&mut self) {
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
