//! The engine and the compiled code all instances share, and the limits of a call.

use std::sync::OnceLock;
use std::time::Duration;

use wasmtime::component::{HasSelf, Linker};
use wasmtime::{Config, Engine};

use crate::api::bindings::Plugin;
use crate::services::runtime::{Shared, State, TICK};

/// The longest one call into a plugin may take; then the plugin is stopped.
pub const CALL_LIMIT: Duration = Duration::from_secs(10);

/// The most memory a plugin may take.
pub const MEMORY_LIMIT: usize = 512 << 20;

static SHARED: OnceLock<Result<Shared, String>> = OnceLock::new();

pub(in crate::services::runtime) fn shared() -> Result<&'static Shared, String> {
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
