//! The plugins' compiled code (release 0.9.0, memory): one compiled component per process, which
//! a plugin's instances share — its service and each window's —, mapped from the cache in
//! `paths::cache_dir()`. Before, every instance loaded its own copy of the code (FluxGram: 6.4 MB
//! per instance; all the author's plugins in two windows: 34 MB).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use wasmtime::Engine;
use wasmtime::component::Component;

use crate::log::{Level, PluginLog};

/// The compiled component of `bytes`, one per process: the first instance loads it from the cache
/// or compiles it ([`load_or_compile`]); the others, waiting for it if it is still loading, take
/// the same one. It goes when the plugin's last instance stops.
pub(crate) fn component(
    engine: &Engine,
    bytes: &[u8],
    log: &PluginLog,
) -> wasmtime::Result<Arc<Component>> {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    engine.precompile_compatibility_hash().hash(&mut hasher);
    let name = format!("{:016x}-{}.cwasm", hasher.finish(), bytes.len());
    let slot = {
        let mut slots = loaded().lock().unwrap_or_else(|e| e.into_inner());
        // The slots of code nobody runs any more (a plugin rebuilt, updated or stopped), unless
        // an instance is taking one right now.
        slots.retain(|_, slot| {
            Arc::strong_count(slot) > 1 || slot.try_lock().map_or(true, |c| c.strong_count() > 0)
        });
        slots.entry(name.clone()).or_default().clone()
    };
    // Held while the component loads or compiles: the instances starting together compile it
    // once.
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(component) = slot.upgrade() {
        log.write(Level::Debug, "Runs the code its other instance loaded");
        return Ok(component);
    }
    let component = Arc::new(load_or_compile(engine, bytes, &name, log)?);
    *slot = Arc::downgrade(&component);
    Ok(component)
}

/// The compiled components the instances run, by the name of their cache file (it names the
/// component's bytes and the engine's settings), each in a slot of its own ([`component`]).
type Slots = HashMap<String, Arc<Mutex<Weak<Component>>>>;

fn loaded() -> &'static Mutex<Slots> {
    static LOADED: OnceLock<Mutex<Slots>> = OnceLock::new();
    LOADED.get_or_init(Default::default)
}

/// The compiled component: from the cache file `name`, or compiled by Cranelift and put there.
/// Says which in the log, with the time.
///
/// The code is mapped from the cache file rather than copied into the process: its pages are the
/// file's, which the system may drop and read again, and they don't count toward Flux's memory
/// (release 0.9.0: the copies were 21.5 MB of the author's plugins in one window). Nobody writes a
/// cache file in place — a new one replaces it whole — so the mapped code never changes under a
/// running plugin; on Windows a mapped file can't be removed, and [`trim_cache`] leaves it for later.
fn load_or_compile(
    engine: &Engine,
    bytes: &[u8],
    name: &str,
    log: &PluginLog,
) -> wasmtime::Result<Component> {
    let dir = crate::paths::cache_dir();
    let file = dir.join(name);
    let started = Instant::now();
    // SAFETY: the file is Flux's own cache, written below for this engine (its compatibility hash
    // is in the name) and never changed in place; `deserialize_file` checks the header and the
    // version, and a file it refuses is compiled again.
    if file.is_file()
        && let Ok(component) = unsafe { Component::deserialize_file(engine, &file) }
    {
        log.write(
            Level::Debug,
            &format!("Loaded from the cache in {} ms", millis(started.elapsed())),
        );
        // Recently used: the cache keeps it over older ones.
        if let Ok(cached) = std::fs::File::options().append(true).open(&file) {
            let _ = cached.set_modified(std::time::SystemTime::now());
        }
        return Ok(component);
    }
    // An engine keeps Cranelift's working memory for reuse after it compiles, until it is gone
    // (release 0.9.0, heap profile: 110–150 MB after the plugins and grammars of a cold start, kept
    // for the whole session): a short-lived engine with the same settings compiles, and the
    // process's engine only loads the result.
    let compiled = {
        let compiler = Engine::new(&crate::runtime::config())?;
        Component::new(&compiler, bytes)?.serialize()?
    };
    log.write(
        Level::Debug,
        &format!("Compiled in {} ms", millis(started.elapsed())),
    );
    let _ = std::fs::create_dir_all(&dir);
    let temp = file.with_extension(format!("tmp{}", std::process::id()));
    let cached = std::fs::write(&temp, &compiled).is_ok() && std::fs::rename(&temp, &file).is_ok();
    if !cached {
        let _ = std::fs::remove_file(&temp);
    }
    trim_cache(&dir);
    // SAFETY: as above — the file was written just now from `compiled`, made by an engine with
    // the same settings as `engine` (`runtime::config`).
    if cached && let Ok(component) = unsafe { Component::deserialize_file(engine, &file) } {
        return Ok(component);
    }
    // No cache to map (a read-only or full disk): a copy of the code in memory, as before.
    // SAFETY: made just now by an engine with the same settings as `engine` (`runtime::config`);
    // `deserialize` checks the header and the version all the same.
    unsafe { Component::deserialize(engine, &compiled) }
}

/// The compiled components the cache keeps: every rebuild of a plugin under development adds
/// one, so the least recently used go.
const CACHE_FILES: usize = 64;

fn trim_cache(dir: &std::path::Path) {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "cwasm"))
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
        .collect();
    if files.len() <= CACHE_FILES {
        return;
    }
    files.sort();
    for (_, path) in &files[..files.len() - CACHE_FILES] {
        let _ = std::fs::remove_file(path);
    }
}

fn millis(duration: Duration) -> String {
    format!("{:.1}", duration.as_secs_f64() * 1000.)
}

/// The component's compiled code in memory, for the report: which code it is (the plugin's
/// instances share one) and its bytes.
pub(crate) fn code_of(component: &Arc<Component>) -> crate::memory::Code {
    let range = component.image_range();
    crate::memory::Code {
        id: Arc::as_ptr(component) as usize,
        bytes: (range.end as usize).saturating_sub(range.start as usize),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The instances of a plugin run one compiled component: compiled once even when they start
    /// together, gone with the last of them (release 0.9.0, memory).
    #[test]
    fn instances_share_one_compiled_component() {
        // Bytes of their own: not in the cache yet, and no other test's instances run them.
        let Some(bytes) = crate::tests::unique_wasm("runtime.shared-component") else {
            return;
        };
        let engine = crate::runtime::engine();
        let said = |log: &PluginLog| {
            log.lines()
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>()
                .join("\n")
        };

        let logs = [PluginLog::memory(), PluginLog::memory()];
        let [one, two] = std::thread::scope(|scope| {
            logs.each_ref()
                .map(|log| scope.spawn(|| component(engine, &bytes, log).unwrap()))
                .map(|thread| thread.join().unwrap())
        });
        assert!(Arc::ptr_eq(&one, &two));
        let compiled = logs
            .iter()
            .filter(|log| said(log).contains("Compiled in"))
            .count();
        assert_eq!(compiled, 1, "{} / {}", said(&logs[0]), said(&logs[1]));

        // The last of them stops: the next instance loads the code again, from the cache.
        drop((one, two));
        let log = PluginLog::memory();
        let three = component(engine, &bytes, &log).unwrap();
        assert!(
            said(&log).contains("Loaded from the cache"),
            "{}",
            said(&log)
        );
        drop(three);
    }
}
