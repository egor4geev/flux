use flux_lsp::config::deep_merge;
use flux_run::{RunSpec, login_shell_command};

use crate::api::{DebugAdapter, DebugError, DebugLaunch, DebugRequest, StartKind, Transport};
use crate::model::launching::Filling;
use crate::services::preparing::{free_port, program_in};

/// For an adapter Flux knows nothing about but what a plugin or the project says.
pub(in crate::services::preparing) fn custom(
    adapter: &DebugAdapter,
    request: &DebugRequest,
    spec: &RunSpec,
) -> Result<DebugLaunch, DebugError> {
    let listens = adapter.args.iter().any(|arg| arg.contains("{port}"));
    let port = listens.then(free_port).transpose()?;
    let filling = Filling {
        port,
        ..Filling::new(&request.root, spec)
    };
    let debug = request.config.debug.as_ref();
    let mut arguments = filling.value(&adapter.arguments);
    if let Some(over) = debug.and_then(|debug| debug.arguments.as_ref()) {
        deep_merge(&mut arguments, &filling.value(over));
    }
    let args: Vec<String> = adapter.args.iter().map(|arg| filling.text(arg)).collect();
    // As a run's program: with the variables of the user's shell, and what it starts has them too.
    let command = program_in(&request.root, &filling.text(&adapter.command));
    let (program, args) = login_shell_command(&command, &args);
    Ok(DebugLaunch {
        adapter: adapter.id.clone(),
        root: request.root.clone(),
        program: program.into(),
        args,
        env: adapter.env.clone().into_iter().collect(),
        cwd: request.root.clone(),
        transport: match port {
            Some(port) => Transport::Tcp { port },
            None => Transport::Stdio,
        },
        start: match debug.is_some_and(|debug| debug.attach) {
            true => StartKind::Attach,
            false => adapter.start,
        },
        arguments,
        page: None,
    })
}

#[cfg(test)]
mod tests {
    use flux_run::{RunConfig, RunDebug, resolve_spec};
    use serde_json::json;

    use super::*;
    use crate::model::adapters::AdapterRegistry;

    fn launch(adapter: &DebugAdapter, debug: Option<RunDebug>) -> DebugLaunch {
        let mut config = RunConfig::new_project("proj-1", "Server");
        config.command = "php -S localhost:80".into();
        config.debug = debug;
        let request = DebugRequest {
            root: std::env::temp_dir(),
            config,
            tests: Vec::new(),
        };
        let spec = resolve_spec(&request.config, &request.root).unwrap();
        custom(adapter, &request, &spec).unwrap()
    }

    #[test]
    fn an_adapter_with_a_port_is_talked_to_over_it() {
        let ours = AdapterRegistry::default();
        let adapter = DebugAdapter {
            command: "tools/php-debug".into(),
            args: vec!["--server={port}".into()],
            arguments: json!({ "args": "{args}", "stopOnEntry": false }),
            ..ours.get("debugpy").unwrap().clone()
        };
        let made = launch(&adapter, None);
        let Transport::Tcp { port } = made.transport else {
            panic!("{:?}", made.transport);
        };
        assert_eq!(made.args.last(), Some(&format!("--server={port}")));
        let command = std::env::temp_dir().join("tools/php-debug");
        let said = [vec![made.program.to_string_lossy().into_owned()], made.args].concat();
        assert!(
            said.contains(&command.to_string_lossy().into_owned()),
            "{said:?}"
        );
        assert_eq!(made.arguments["args"], json!(["-S", "localhost:80"]));
        assert_eq!(made.start, StartKind::Launch);
    }

    #[test]
    fn a_configuration_has_the_last_word() {
        let ours = AdapterRegistry::default();
        let adapter = DebugAdapter {
            arguments: json!({ "stopOnEntry": false, "cwd": "{cwd}" }),
            ..ours.get("debugpy").unwrap().clone()
        };
        let debug = RunDebug {
            attach: true,
            arguments: Some(json!({ "stopOnEntry": true, "host": "{command}" })),
            ..RunDebug::default()
        };
        let made = launch(&adapter, Some(debug));
        assert_eq!(made.transport, Transport::Stdio);
        assert_eq!(made.start, StartKind::Attach);
        assert_eq!(made.arguments["stopOnEntry"], json!(true));
        assert_eq!(made.arguments["host"], json!("php"));
        assert!(made.arguments["cwd"].is_string());
    }
}
