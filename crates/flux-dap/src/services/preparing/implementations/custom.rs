use std::path::PathBuf;

use flux_lsp::Install;
use serde_json::json;

use crate::api::DebugError;
use crate::services::preparing::{Task, Told, program_in, python};

/// Where `install` has put the adapter.
const FOLDER: &str = "{adapter-dir}";

/// For an adapter Flux knows nothing about but what a plugin or the project says.
pub(in crate::services::preparing) fn told(task: &Task) -> Result<Told, DebugError> {
    if !task.attaches() {
        task.pre_launch()?;
    }
    let adapter = task.adapter;
    let entry = installed(task)?;
    let mut filling = task.filling(entry.as_deref())?;
    // As the project writes it: `tools/adapter` is its own, `node` is looked for.
    let command = program_in(&task.request.root, &filling.text(&adapter.command));
    let by_name = !command.contains(['/', '\\']);
    let program = match entry {
        _ if !by_name || task.find(&command).is_some() => command,
        // The recipe brings the program itself.
        Some(entry) if !names_folder(task) => entry.to_string_lossy().into_owned(),
        // An adapter in JavaScript needs no Node.js of the user's.
        _ if command == "node" => task.own_node()?.to_string_lossy().into_owned(),
        _ => return Err(DebugError::MissingProgram(command)),
    };
    // A run starts anywhere, the adapter in the project as it is open.
    filling.command.clone_from(&task.spec.program);
    Ok(Told {
        program,
        args: task.args(&filling),
        cwd: task.request.root.clone(),
        arguments: json!({}),
        page: None,
        shares_output: false,
        filling,
    })
}

fn names_folder(task: &Task) -> bool {
    let adapter = task.adapter;
    (adapter.args.iter().chain([&adapter.command])).any(|text| text.contains(FOLDER))
}

/// The adapter by its recipe, unless the machine has it.
fn installed(task: &Task) -> Result<Option<PathBuf>, DebugError> {
    let adapter = task.adapter;
    let Some(recipe) = &adapter.install else {
        return Ok(None);
    };
    if !names_folder(task) && task.find(&adapter.command).is_some() {
        return Ok(None);
    }
    let python = match recipe {
        Install::PyPi { .. } => Some(python::version(task, &adapter.command)?),
        _ => None,
    };
    task.install(recipe, python).map(Some)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use flux_lsp::Install;
    use flux_run::{RunConfig, RunDebug};
    use futures::channel::mpsc::TryRecvError;
    use serde_json::json;

    use crate::api::{
        DebugAdapter, DebugError, DebugEvent, DebugLaunch, DebugRequest, StartKind, Transport,
    };
    use crate::model::adapters::AdapterRegistry;
    use crate::{DebugSession, prepare};

    /// What `command` comes to with `adapter`: a session prepares it and goes no further.
    fn launch(adapter: DebugAdapter, debug: RunDebug) -> Result<DebugLaunch, DebugError> {
        let root = std::env::temp_dir().join(format!("flux-dap-custom-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut config = RunConfig::new_project("proj-1", "Server");
        config.command = "php -S localhost:80".into();
        config.debug = Some(RunDebug {
            adapter: Some(adapter.id.clone()),
            ..debug
        });
        let request = DebugRequest {
            root,
            config,
            tests: Vec::new(),
        };
        let adapters = AdapterRegistry::default().with([adapter]);
        let (tell, told) = std::sync::mpsc::channel();
        let _session = DebugSession::start(
            move |preparing| {
                let _ = tell.send(prepare(preparing, &adapters, &request, &[]));
                Err(DebugError::Canceled)
            },
            Vec::new(),
        );
        told.recv().unwrap()
    }

    fn php(args: &[&str]) -> DebugAdapter {
        DebugAdapter {
            id: "php".into(),
            command: "tools/php-debug".into(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            install: None,
            arguments: json!({ "args": "{args}", "stopOnEntry": false }),
            ..AdapterRegistry::default().get("debugpy").unwrap().clone()
        }
    }

    #[test]
    fn an_adapter_with_a_port_is_talked_to_over_it() {
        let made = launch(php(&["--server={port}"]), RunDebug::default()).unwrap();
        let Transport::Tcp { port } = made.transport else {
            panic!("{:?}", made.transport);
        };
        assert_eq!(made.args.last(), Some(&format!("--server={port}")));
        let command = made.root.join("tools/php-debug");
        let said = [vec![made.program.to_string_lossy().into_owned()], made.args].concat();
        assert!(
            said.contains(&command.to_string_lossy().into_owned()),
            "{said:?}"
        );
        assert_eq!(made.arguments["args"], json!(["-S", "localhost:80"]));
        assert_eq!(made.start, StartKind::Launch);
        // Not the folder Flux itself was started in.
        let folder = made.env.iter().find(|(key, _)| key == "PWD");
        let folder = folder.map(|(_, folder)| Path::new(folder));
        assert_eq!(folder, cfg!(unix).then_some(made.cwd.as_path()));
    }

    #[test]
    fn a_configuration_has_the_last_word() {
        let debug = RunDebug {
            attach: true,
            arguments: Some(json!({ "stopOnEntry": true, "host": "{command}" })),
            ..RunDebug::default()
        };
        let made = launch(php(&[]), debug).unwrap();
        assert_eq!(made.transport, Transport::Stdio);
        assert_eq!(made.start, StartKind::Attach);
        assert_eq!(made.arguments["stopOnEntry"], json!(true));
        assert_eq!(made.arguments["host"], json!("php"));
    }

    /// The PHP of `docs/languages.md`: installed from GitHub, it introduces itself.
    #[test]
    #[ignore = "downloads the adapter"]
    fn the_adapter_of_the_guide_answers() {
        let dir = std::env::var_os("FLUX_DEBUG_DIR").expect("a folder for adapters");
        flux_lsp::install::set_dir(dir.into());
        let entry = "extension/out/phpDebug.js";
        let adapter = DebugAdapter {
            command: "node".into(),
            install: Some(Install::GitHubArchive {
                repo: "xdebug/vscode-php-debug".into(),
                assets: [("any".into(), "php-debug-{version}.vsix".into())].into(),
                entry: entry.into(),
            }),
            arguments: json!({
                "program": "{program}", "args": "{args}", "cwd": "{cwd}", "env": "{env}", "port": 0,
            }),
            ..php(&[&format!("{{adapter-dir}}/{entry}"), "--server={port}"])
        };
        let launch = launch(adapter, RunDebug::default()).unwrap();
        let (_session, mut events) = DebugSession::start(|_| Ok(launch), Vec::new()).unwrap();
        let end = Instant::now() + Duration::from_secs(30);
        let mut told = Vec::new();
        let introduced = |event: &DebugEvent| matches!(event, DebugEvent::Capabilities(_));
        while Instant::now() < end && !told.iter().any(introduced) {
            match events.try_recv() {
                Ok(batch) => told.extend(batch),
                Err(TryRecvError::Closed) => break,
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        assert!(told.iter().any(introduced), "{told:?}");
    }

    #[test]
    fn an_adapter_that_isnt_there_is_named() {
        let missing = DebugAdapter {
            command: "flux-no-such-adapter".into(),
            ..php(&[])
        };
        let refused = launch(missing, RunDebug::default());
        let name = "flux-no-such-adapter".to_string();
        assert_eq!(refused, Err(DebugError::MissingProgram(name)));
    }
}
