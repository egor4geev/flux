//! Installs every server of the fixtures (the ten Flux had built in before its language plugins)
//! that is not on the machine into Flux's real servers directory, so that Flux finds them ready:
//! `cargo test -p flux-lsp --test install -- --ignored --nocapture`. `FLUX_SERVERS_DIR` sets another
//! directory.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use flux_lsp::install::{self, Progress};

mod fixtures {
    use flux_lsp::config::{Install, ServerConfig};
    include!("fixtures/servers.rs");
}

use fixtures::default_servers;

fn servers_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FLUX_SERVERS_DIR") {
        return dir.into();
    }
    let home = std::env::var_os("HOME").expect("HOME");
    PathBuf::from(home).join("Library/Application Support/flux/servers")
}

#[test]
#[ignore]
fn install_every_server() {
    install::set_dir(servers_dir());
    let cancel = AtomicBool::new(false);
    let mut failed = Vec::new();
    for config in default_servers() {
        if let Err(reason) = install::check(&config) {
            eprintln!("{}: can't install here: {reason}", config.name);
            continue;
        }
        let started = Instant::now();
        let last = Mutex::new(String::new());
        let progress = |p: Progress| {
            let mut last = last.lock().unwrap();
            if *last != p.text {
                eprintln!("  {}: {}", config.name, p.text);
                *last = p.text;
            }
        };
        match install::install(&config, &progress, &cancel) {
            Ok(()) => eprintln!(
                "{}: {:?} ({:.1?})",
                config.name,
                config.resolve_command(),
                started.elapsed()
            ),
            Err(err) => {
                eprintln!("{}: FAILED: {err}", config.name);
                failed.push(config.name.clone());
            }
        }
        if config.resolve_command().is_none() {
            failed.push(config.name.clone());
        }
    }
    assert!(failed.is_empty(), "not installed: {failed:?}");
}

/// Downloads the real `clangd` release from GitHub into `FLUX_SERVERS_DIR` (or a tempdir), checks
/// binary architectures (`file`), `--version`, `lib/clang/*/include/stddef.h`, live LSP startup
/// against `<vector>` and `<stddef.h>`, and clean removal via `install::uninstall`. The server is
/// tried on a project when `FLUX_CPP_DEMO_DIR` names one: `src/main.cpp`, `src/list.c` and their
/// `compile_commands.json`.
#[test]
#[ignore = "downloads clangd (100 MB)"]
fn real_clangd_from_github() {
    use flux_lsp::config::{Install, ServerConfig};
    use std::process::Command;

    let temp = tempfile::tempdir().unwrap();
    let dir = std::env::var_os("FLUX_SERVERS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| temp.path().to_path_buf());
    std::fs::create_dir_all(&dir).unwrap();
    install::set_dir(dir.clone());

    let config = ServerConfig {
        name: "clangd".into(),
        command: "clangd".into(),
        args: Vec::new(),
        extensions: vec!["c".into(), "cpp".into(), "hpp".into(), "h".into()],
        file_names: Vec::new(),
        file_patterns: Vec::new(),
        initialization_options: None,
        settings: None,
        install: Some(Install::GitHubRelease {
            repo: "clangd/clangd".into(),
            asset: "clangd-mac-{tag}.zip".into(),
            bin: "clangd".into(),
        }),
        env: Default::default(),
        secondary: false,
        activation: None,
    };
    let cancel = AtomicBool::new(false);
    let last = Mutex::new(String::new());
    let progress = |p: Progress| {
        let mut last = last.lock().unwrap();
        if *last != p.text {
            eprintln!("  clangd: {}", p.text);
            *last = p.text;
        }
    };
    install::update(&config, &progress, &cancel).expect("download and install clangd");

    let bin = dir.join("clangd/bin/clangd");
    assert!(bin.is_file(), "missing {}", bin.display());
    let file_out = Command::new("file").arg(&bin).output().unwrap();
    eprintln!("file: {}", String::from_utf8_lossy(&file_out.stdout).trim());
    let ver_out = Command::new(&bin).arg("--version").output().unwrap();
    assert!(ver_out.status.success());
    eprintln!(
        "version: {}",
        String::from_utf8_lossy(&ver_out.stdout).trim()
    );
    let manifest = std::fs::read_to_string(dir.join("clangd/install.json")).unwrap();
    eprintln!("install.json: {}", manifest.trim());
    let lib_clang = dir.join("clangd/lib/clang");
    assert!(
        std::fs::read_dir(&lib_clang)
            .unwrap()
            .flatten()
            .any(|e| e.path().join("include/stddef.h").is_file()),
        "stddef.h missing under {}",
        lib_clang.display()
    );

    if let Some(demo) = std::env::var_os("FLUX_CPP_DEMO_DIR").map(PathBuf::from) {
        verify_installed_clangd_lsp(&bin, &config, &demo);
    }
    if std::env::var_os("FLUX_KEEP_INSTALLED").is_none() {
        install::uninstall(&config).expect("uninstall clangd");
        assert!(!dir.join("clangd").exists(), "clangd folder removed");
        eprintln!("uninstalled cleanly");
    }
}

fn verify_installed_clangd_lsp(
    bin: &std::path::Path,
    config: &flux_lsp::config::ServerConfig,
    demo: &std::path::Path,
) {
    use flux_lsp::lsp_types::notification::DidOpenTextDocument;
    use flux_lsp::lsp_types::{DiagnosticSeverity, DidOpenTextDocumentParams, TextDocumentItem};
    use flux_lsp::position::uri_from_path;
    use flux_lsp::{LanguageServer, ServerEvent};
    use std::time::Duration;

    let direct = flux_lsp::config::ServerConfig {
        command: bin.to_string_lossy().into_owned(),
        ..config.clone()
    };
    let (server, mut rx) = LanguageServer::start(&direct, demo).expect("start installed clangd");
    for (rel, lang_id) in [("src/main.cpp", "cpp"), ("src/list.c", "c")] {
        let path = demo.join(rel);
        server.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri_from_path(&path),
                language_id: lang_id.into(),
                version: 1,
                text: std::fs::read_to_string(&path).unwrap(),
            },
        });
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    let (mut saw_main, mut saw_list) = (false, false);
    while Instant::now() < deadline && !(saw_main && saw_list) {
        match rx.try_recv() {
            Ok(ServerEvent::Diagnostics(params)) => {
                let uri = params.uri.as_str();
                let errors: Vec<_> = params
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Some(DiagnosticSeverity::ERROR))
                    .map(|d| d.message.as_str())
                    .collect();
                eprintln!(
                    "diagnostics {uri}: {} total, {} errors: {errors:?}",
                    params.diagnostics.len(),
                    errors.len()
                );
                if uri.ends_with("main.cpp") {
                    assert!(errors.is_empty(), "main.cpp errors: {errors:?}");
                    saw_main = true;
                }
                if uri.ends_with("list.c") {
                    assert!(errors.is_empty(), "list.c errors: {errors:?}");
                    saw_list = true;
                }
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    assert!(saw_main && saw_list, "main={saw_main} list={saw_list}");
    futures::executor::block_on(server.shutdown());
}
