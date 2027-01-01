use flux_run::{RunConfig, RunDebug};
use serde_json::{Value, json};

use crate::run::api::RunRequest;

/// The configuration no project has: made of what the agent has given.
const ID: &str = "agent-attach";

/// To join a program by the debugger's id with a port or a process, as `debug_attach` is asked.
pub(crate) fn attach_request(input: &Value) -> Result<RunRequest, String> {
    const WANTED: &str =
        "Supply adapter with either port (1–65535; host is optional) or process_id.";
    let adapter = input["adapter"].as_str().ok_or(WANTED)?;
    let port = input["port"]
        .as_u64()
        .filter(|port| (1..=65535).contains(port));
    let process = input["process_id"]
        .as_u64()
        .filter(|process| (1..=u32::MAX as u64).contains(process));
    let named = |key: &str| input.get(key).is_some();
    let arguments = match (port, process) {
        (Some(port), None) if !named("process_id") => {
            let host = input["host"].as_str().unwrap_or("127.0.0.1");
            match adapter {
                "debugpy" => json!({ "connect": { "host": host, "port": port } }),
                "js-debug" => json!({ "address": host, "port": port }),
                "delve" => json!({ "mode": "remote", "host": host, "port": port }),
                _ => json!({ "host": host, "port": port }),
            }
        }
        (None, Some(process)) if !named("port") && !named("host") => match adapter {
            "codelldb" => json!({ "pid": process }),
            _ => json!({ "processId": process }),
        },
        _ => return Err(WANTED.into()),
    };
    let mut config = RunConfig::new_project(ID, "Attach");
    config.command = "attach".into();
    config.debug = Some(RunDebug {
        adapter: Some(adapter.into()),
        attach: true,
        arguments: Some(arguments),
        ..RunDebug::default()
    });
    Ok(RunRequest {
        from_mark: true,
        ..RunRequest::configuration(config)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_a_port_or_a_process_and_never_both() {
        let arguments = |input: Value| {
            let debug = attach_request(&input)?.config.debug.unwrap();
            Ok::<_, String>(debug.arguments.unwrap())
        };
        assert_eq!(
            arguments(json!({ "adapter": "js-debug", "port": 9229 })),
            Ok(json!({ "address": "127.0.0.1", "port": 9229 }))
        );
        assert_eq!(
            arguments(json!({ "adapter": "codelldb", "process_id": 7 })),
            Ok(json!({ "pid": 7 }))
        );
        for wrong in [
            json!({ "adapter": "delve" }),
            json!({ "adapter": "delve", "port": 70000 }),
            json!({ "adapter": "delve", "port": 1, "process_id": 7 }),
            json!({ "adapter": "delve", "host": "localhost", "process_id": 7 }),
            json!({ "port": 1 }),
        ] {
            assert!(arguments(wrong).unwrap_err().starts_with("Supply adapter"));
        }
    }
}
