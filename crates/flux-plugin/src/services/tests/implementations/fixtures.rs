//! The probe's fixtures: this run's folders, the probe built and its manifests, a probe started.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::channel::mpsc::unbounded;
use serde_json::{Map, Value};

use crate::log::PluginLog;
use crate::registry::{PluginEntry, PluginSource, load_dir};
use crate::runtime::{Instance, InstanceConfig};
use crate::tests::Probe;

/// Serializes tests that register on the global `claude_remote::watch` bus and call `broadcast`.
pub(crate) fn remote_broadcast_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<std::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// This run's folder: the plugins' home (data, cache, logs), the plugins, the projects.
pub(crate) fn scratch() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("flux-plugin-tests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::paths::override_home(dir.join("home"));
        dir
    })
}

/// A new empty folder in the scratch folder.
pub(crate) fn temp_dir(name: &str) -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let dir = scratch().join(format!("{name}-{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The probe plugin's component.
pub(crate) fn probe_wasm() -> Option<&'static [u8]> {
    static WASM: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    WASM.get_or_init(|| {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture = crate_dir.join("tests/fixtures/probe");
        let target = crate_dir.join("../../target/plugin-fixtures");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let mut command = Command::new(cargo);
        command
            .args([
                "build",
                "--release",
                "--quiet",
                "--target",
                crate::dev::TARGET,
            ])
            .arg("--target-dir")
            .arg(&target)
            .current_dir(&fixture);
        crate::dev::clean_env(&mut command);
        let output = command.output().ok()?;
        if !output.status.success() {
            eprintln!(
                "skipped: the probe plugin didn't build (is the wasm32-wasip2 target \
                 installed?):\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return None;
        }
        std::fs::read(target.join("wasm32-wasip2/release/flux_plugin_probe.wasm")).ok()
    })
    .as_deref()
}

/// The probe's bytes with a custom section naming `tag` at the end: a component of its own — the
/// instances of a plugin share its compiled code by its bytes (`runtime::component`), so the
/// tests' probes otherwise run one code — and one not in the cache yet in this run.
pub(crate) fn unique_wasm(tag: &str) -> Option<Vec<u8>> {
    static RUN: OnceLock<String> = OnceLock::new();
    let run = RUN.get_or_init(|| format!("{:?}", std::time::SystemTime::now()));
    let name = b"flux-test";
    let payload = format!("{tag} {run}");
    let size = 1 + name.len() + payload.len();
    assert!(size < 128, "one byte of LEB128: {payload}");
    let mut bytes = probe_wasm()?.to_vec();
    bytes.extend([0, size as u8, name.len() as u8]);
    bytes.extend(name);
    bytes.extend(payload.as_bytes());
    Some(bytes)
}

/// [`probe`] with code of its own ([`unique_wasm`]).
pub(in crate::services::tests) fn unique_probe(id: &str, project: &str) -> Option<PluginEntry> {
    let wasm = unique_wasm(id)?;
    Some(plugin_folder(
        id,
        crate::API_VERSION,
        &wasm,
        &format!("project = \"{project}\""),
        &[],
        "",
    ))
}

/// A plugin folder with the probe component, a manifest with `project` access and the probe's
/// commands, and a Russian table.
pub(in crate::services::tests) fn probe(id: &str, project: &str) -> Option<PluginEntry> {
    probe_with(id, &format!("project = \"{project}\""), &[])
}

/// The probe with `permissions` (the lines of `[permissions]`) and more commands (`net:…`,
/// `proc:…`).
pub(in crate::services::tests) fn probe_with(
    id: &str,
    permissions: &str,
    more_commands: &[&str],
) -> Option<PluginEntry> {
    probe_manifest(id, permissions, more_commands, "")
}

/// The probe with `extra` at the end of its manifest: tool windows, status bar items, settings
/// (part 10.3).
pub(in crate::services::tests) fn probe_manifest(
    id: &str,
    permissions: &str,
    more_commands: &[&str],
    extra: &str,
) -> Option<PluginEntry> {
    let wasm = probe_wasm()?;
    Some(plugin_folder(
        id,
        crate::API_VERSION,
        wasm,
        permissions,
        more_commands,
        extra,
    ))
}

/// A plugin folder: the component `wasm`, a manifest for the API `api` with `permissions`, the
/// probe's commands and more, a `greeting` setting and `extra`; a Russian table.
pub(in crate::services::tests) fn plugin_folder(
    id: &str,
    api: &str,
    wasm: &[u8],
    permissions: &str,
    more_commands: &[&str],
    extra: &str,
) -> PluginEntry {
    let dir = temp_dir(id);
    let commands = [
        "context",
        "hello",
        "echo",
        "panic",
        "spin",
        "oom",
        "search",
        "store",
        "load",
        "read-project",
        "write-data",
        "setting",
        "translate",
    ]
    .iter()
    .chain(more_commands)
    .map(|command| format!("[[commands]]\nid = \"{command}\"\ntitle = \"{command}\"\n"))
    .collect::<Vec<_>>()
    .join("\n");
    let manifest = format!(
        "id = \"{id}\"\nname = \"Probe\"\nversion = \"0.1.0\"\napi = \"{api}\"\nwasm = \
         \"probe.wasm\"\n\n[permissions]\n{permissions}\n\n{commands}\n\
         [[settings]]\nkey = \"greeting\"\ntitle = \"Greeting\"\ntype = \"string\"\ndefault = \
         \"hello from the manifest\"\n\n{extra}\n"
    );
    std::fs::write(dir.join("flux-plugin.toml"), manifest).unwrap();
    std::fs::write(dir.join("probe.wasm"), wasm).unwrap();
    std::fs::create_dir_all(dir.join("locales")).unwrap();
    std::fs::write(dir.join("locales/ru.toml"), "\"Hello\" = \"Привет\"\n").unwrap();
    load_dir(&dir, PluginSource::Installed).unwrap()
}

/// The context of a command run from the palette, with no document.
pub(in crate::services::tests) fn palette() -> crate::api::types::CommandContext {
    crate::api::types::CommandContext {
        source: crate::api::types::CommandSource::Palette,
        editor: None,
        selections: Vec::new(),
        paths: Vec::new(),
        argument: None,
    }
}

/// The context of a command run by a notification's action that carries `argument`.
pub(in crate::services::tests) fn with_argument(
    argument: &str,
) -> crate::api::types::CommandContext {
    crate::api::types::CommandContext {
        source: crate::api::types::CommandSource::Notification,
        argument: Some(argument.into()),
        ..palette()
    }
}

pub(in crate::services::tests) fn start(
    entry: PluginEntry,
    root: Option<PathBuf>,
    settings: Map<String, Value>,
) -> Probe {
    start_in(entry, root, settings, "en")
}

pub(in crate::services::tests) fn start_in(
    entry: PluginEntry,
    root: Option<PathBuf>,
    settings: Map<String, Value>,
    language: &str,
) -> Probe {
    start_with(
        entry,
        crate::runtime::InstanceRole::Window(1),
        root,
        settings,
        language,
    )
}

/// The probe as a window's instance (its id) or as the service.
pub(in crate::services::tests) fn start_as(
    entry: PluginEntry,
    role: crate::runtime::InstanceRole,
) -> Probe {
    start_with(entry, role, None, Map::new(), "en")
}

fn start_with(
    entry: PluginEntry,
    role: crate::runtime::InstanceRole,
    root: Option<PathBuf>,
    settings: Map<String, Value>,
    language: &str,
) -> Probe {
    let (messages, receiver) = unbounded();
    let log = PluginLog::memory();
    let instance = Instance::start(InstanceConfig {
        role,
        entry: std::sync::Arc::new(entry),
        project_root: root,
        language: language.into(),
        settings,
        messages,
        log: log.clone(),
    });
    let mut probe = Probe {
        instance,
        messages: receiver,
        log,
    };
    probe.expect_started();
    probe
}
