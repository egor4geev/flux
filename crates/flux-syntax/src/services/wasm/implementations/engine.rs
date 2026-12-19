use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use tree_sitter::{WasmStore, wasmtime as wt};

/// The folder of compiled grammars, if the application named one.
static CACHE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The engine, made when the first WebAssembly grammar loads.
static ENGINE: OnceLock<Result<wt::Engine, String>> = OnceLock::new();

/// The cache of compiled grammars, shared by every engine of grammars: made with the engine.
static CACHE: OnceLock<Option<wt::Cache>> = OnceLock::new();

/// Keeps compiled WebAssembly grammars in `dir` between launches. Call it before the first grammar
/// loads: the engine is made once.
pub fn set_wasm_cache_dir(dir: PathBuf) {
    *CACHE_DIR.lock().unwrap() = Some(dir);
}

/// The process's engine for WebAssembly grammars.
fn engine() -> Result<&'static wt::Engine, String> {
    ENGINE
        .get_or_init(|| {
            wt::Engine::new(&config()).map_err(|err| format!("WebAssembly engine: {err}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The settings of every engine of grammars: the process's engine and the short-lived ones of
/// [`compile_aside`] must agree, or a module one of them puts into the cache doesn't fit the other.
fn config() -> wt::Config {
    let mut config = wt::Config::new();
    config.parallel_compilation(true);
    if let Some(cache) = shared_cache() {
        config.cache(Some(cache));
    }
    config
}

/// The cache of compiled grammars, if the application named a folder and it could be made.
fn shared_cache() -> Option<wt::Cache> {
    CACHE
        .get_or_init(|| {
            let dir = CACHE_DIR.lock().unwrap().clone()?;
            // Without the cache grammars still load, only slower.
            cache(dir)
                .map_err(|err| eprintln!("flux: no cache of compiled grammars: {err}"))
                .ok()
        })
        .clone()
}

fn cache(dir: PathBuf) -> Result<wt::Cache, String> {
    std::fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let mut config = wt::CacheConfig::new();
    config.with_directory(dir);
    wt::Cache::new(config).map_err(|err| err.to_string())
}

/// Loads a grammar: `name` is its own name (the module exports `tree_sitter_<name>`). Compiles the
/// module (or takes it from the cache): not on the UI thread.
pub(crate) fn load(name: &str, bytes: &[u8]) -> Result<tree_sitter::Language, String> {
    let engine = engine()?;
    compile_aside(bytes);
    let mut store = WasmStore::new(engine).map_err(|err| err.to_string())?;
    store
        .load_language(name, bytes)
        .map_err(|err| err.to_string())
}

/// Puts the compiled module into the cache with an engine of its own, dropped right after, so that
/// the process's engine only reads it from there. An engine keeps Cranelift's working memory for
/// reuse after it compiles, until it is gone (release 0.9.0, heap profile: 110–150 MB after the
/// grammars and plugins of a cold start, kept for the whole session). A module already in the cache
/// is only read (a few milliseconds). Without the cache the process's engine compiles, as before;
/// a module that doesn't compile fails there too, with its error.
fn compile_aside(bytes: &[u8]) {
    if shared_cache().is_none() {
        return;
    }
    if let Ok(compiler) = wt::Engine::new(&config()) {
        let _ = wt::Module::new(&compiler, bytes);
    }
}

/// A store for a parser of WebAssembly grammars.
pub(crate) fn new_store() -> Result<WasmStore, String> {
    WasmStore::new(engine()?).map_err(|err| err.to_string())
}
