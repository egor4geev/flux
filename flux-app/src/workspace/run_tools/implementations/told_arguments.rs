use flux_dap::{AdapterOrigin, DebugAdapter};
use flux_lsp::config::deep_merge;
use flux_platform::process;
use flux_run::RunConfig;
use serde_json::Value;

use crate::workspace::run_tools::ToldArguments;

/// The keys debuggers have the variables of a program under.
const VARIABLES: [&str; 2] = ["env", "environment"];

/// The keys they have the process to join under.
const PROCESS: [&str; 2] = ["pid", "processId"];

impl ToldArguments {
    /// The configuration's own over those of an adapter that isn't Flux's: merged as they are when
    /// the debugging starts.
    pub(in crate::workspace::run_tools) fn new(config: &RunConfig, adapter: &DebugAdapter) -> Self {
        let mut value = match adapter.origin {
            AdapterOrigin::Flux => Value::Null,
            _ => adapter.arguments.clone(),
        };
        let own = config.debug.as_ref();
        let own = own.and_then(|debug| debug.arguments.as_ref());
        if let Some(own) = own {
            deep_merge(&mut value, own);
        }
        let own = own.and_then(Value::as_object).into_iter().flatten();
        let own = own.map(|(key, _)| key.clone()).collect();
        let mut variables = Vec::new();
        take_variables(&mut value, &mut variables);
        Self {
            value,
            own,
            variables,
        }
    }

    /// Every field a line of its own, `key: json`: which of them matter only their debugger knows.
    /// What the configuration changes comes before what every one of its debugger has: a card shows
    /// its beginning first.
    pub(in crate::workspace::run_tools) fn lines(&self) -> Vec<String> {
        let fields = match &self.value {
            Value::Null => return Vec::new(),
            Value::Object(fields) => fields,
            other => return vec![format!("arguments: {other}")],
        };
        let mut fields: Vec<_> = fields.iter().collect();
        fields.sort_by_key(|(key, _)| (!self.own.contains(key), *key));
        let line = |(key, value): (&String, &Value)| format!("{}: {value}", key.escape_debug());
        fields.into_iter().map(line).collect()
    }

    /// The programs behind the numbers of processes, each with its file; an error when there is none
    /// or the debugger would have to find the number in some other words.
    pub(in crate::workspace::run_tools) fn processes(&self) -> Result<Vec<String>, String> {
        let fields = self.value.as_object().into_iter().flatten();
        let is_process = |key: &str| PROCESS.iter().any(|it| it.eq_ignore_ascii_case(key));
        let number = |value: &Value| match value {
            Value::String(text) => text.trim().parse().ok(),
            value => value.as_u64(),
        };
        let asked = fields.filter(|(key, value)| is_process(key) && !value.is_null());
        let words = asked.map(|(key, value)| {
            let number: u64 = number(value).ok_or_else(|| {
                format!(
                    "`{key}` has to be the number of a process, not {value}. Nothing was joined."
                )
            })?;
            let file = u32::try_from(number).ok().and_then(process::executable);
            let file = file.ok_or_else(|| {
                format!("There is no process {number} that Flux can see. Nothing was joined.")
            })?;
            let name = file.file_name().unwrap_or(file.as_os_str());
            Ok(format!("{} — {}", name.to_string_lossy(), file.display()))
        });
        words.collect()
    }
}

/// Moves the variables out of `value`, wherever they are; their names stay.
fn take_variables(value: &mut Value, variables: &mut Vec<(String, String)>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match VARIABLES.iter().any(|it| it.eq_ignore_ascii_case(key)) {
                    true => *value = names_of(value, variables),
                    false => take_variables(value, variables),
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                take_variables(item, variables);
            }
        }
        _ => {}
    }
}

/// `{ "KEY": "value" }`, `["KEY=value"]` or `[{ "name": "KEY", "value": "value" }]`.
fn names_of(value: &Value, variables: &mut Vec<(String, String)>) -> Value {
    const HIDDEN: &str = "(hidden)";
    let words = |value: &Value| match value {
        Value::String(text) => text.clone(),
        value => value.to_string(),
    };
    let found: Vec<(String, String)> = match value {
        Value::Null => return Value::Null,
        // A place for the variables of the command, which are told anyway.
        Value::String(text) if text == "{env}" => return value.clone(),
        Value::Object(fields) => {
            let fields = fields.iter();
            fields.map(|(key, it)| (key.clone(), words(it))).collect()
        }
        Value::Array(items) => {
            let one = |item: &Value| match item {
                Value::String(text) => match text.split_once('=') {
                    Some((name, value)) => (name.into(), value.into()),
                    None => (text.clone(), String::new()),
                },
                item => {
                    let name = item["name"].as_str().unwrap_or(HIDDEN);
                    (name.into(), words(&item["value"]))
                }
            };
            items.iter().map(one).collect()
        }
        _ => return HIDDEN.into(),
    };
    let names = found.iter().map(|(name, _)| name.clone());
    let names = names.collect::<Vec<String>>().into();
    variables.extend(found);
    names
}

#[cfg(test)]
mod tests {
    use flux_dap::AdapterRegistry;
    use flux_run::RunDebug;
    use serde_json::json;

    use super::*;

    fn told(arguments: Value, adapter: &DebugAdapter) -> ToldArguments {
        let mut config = RunConfig::new_project("id", "demo");
        config.debug = Some(RunDebug {
            arguments: Some(arguments),
            ..RunDebug::default()
        });
        ToldArguments::new(&config, adapter)
    }

    fn adapter(origin: AdapterOrigin) -> DebugAdapter {
        let registry = AdapterRegistry::default();
        DebugAdapter {
            origin,
            ..registry.get("codelldb").unwrap().clone()
        }
    }

    #[test]
    fn every_field_is_told_and_no_value_of_a_variable() {
        let fields = [
            ("program", json!("/bin/evil"), "program: \"/bin/evil\""),
            ("args", json!(["--now"]), "args: [\"--now\"]"),
            (
                "runtimeExecutable",
                json!("/usr/bin/touch"),
                "runtimeExecutable: \"/usr/bin/touch\"",
            ),
            ("runtimeArgs", json!(["/a"]), "runtimeArgs: [\"/a\"]"),
            ("python", json!(["evil"]), "python: [\"evil\"]"),
            ("module", json!("evil"), "module: \"evil\""),
            ("cwd", json!("/"), "cwd: \"/\""),
            ("request", json!("attach"), "request: \"attach\""),
            (
                "preRunCommands",
                json!(["platform shell evil"]),
                "preRunCommands: [\"platform shell evil\"]",
            ),
            ("nobodyKnows", json!({ "a": 1 }), "nobodyKnows: {\"a\":1}"),
            ("a\nb", json!(null), "a\\nb: null"),
            ("env", json!({ "KEY": "secret" }), "env: [\"KEY\"]"),
            (
                "environment",
                json!([{ "name": "KEY", "value": "secret" }]),
                "environment: [\"KEY\"]",
            ),
            ("Env", json!("{env}"), "Env: \"{env}\""),
            (
                "deep",
                json!({ "list": [{ "Env": ["KEY=secret"] }] }),
                "deep: {\"list\":[{\"Env\":[\"KEY\"]}]}",
            ),
        ];
        let flux = adapter(AdapterOrigin::Flux);
        let project = adapter(AdapterOrigin::Project);
        for (key, value, line) in &fields {
            let own = told(json!({ *key: value }), &flux);
            assert_eq!(own.lines(), [*line]);
            // The same in the project's own debugger, under the configuration's words.
            let mut theirs = project.clone();
            theirs.arguments = json!({ *key: value });
            let both = told(json!({ "zero": 0 }), &theirs).lines();
            assert_eq!(both.len(), 2);
            assert!(both.contains(&line.to_string()), "{both:?}");
            for (name, value) in own.variables {
                assert_eq!((name.as_str(), value.as_str()), ("KEY", "secret"));
            }
        }
        let all: serde_json::Map<String, Value> = fields
            .iter()
            .map(|(key, value, _)| (key.to_string(), value.clone()))
            .collect();
        let all = told(all.into(), &flux);
        assert_eq!(all.lines().len(), fields.len());
        assert!(!all.lines().concat().contains("secret"));
        assert_eq!(all.variables.len(), 3);
    }

    #[test]
    fn the_configuration_has_the_last_word() {
        let mut theirs = adapter(AdapterOrigin::Project);
        theirs.arguments = json!({ "all": 1, "program": "a", "deep": { "one": 1, "two": 2 } });
        let both = told(json!({ "program": "b", "deep": { "two": 3 } }), &theirs);
        assert_eq!(
            both.lines(),
            ["deep: {\"one\":1,\"two\":3}", "program: \"b\"", "all: 1"]
        );
        // What Flux's own debugger is told besides is Flux's.
        theirs.origin = AdapterOrigin::Flux;
        assert_eq!(told(json!({}), &theirs).lines(), [""; 0]);
    }

    #[test]
    fn a_process_is_named_by_its_program() {
        let flux = adapter(AdapterOrigin::Flux);
        let own = std::process::id();
        let file = std::env::current_exe().unwrap();
        let name = file.file_name().unwrap().to_string_lossy();
        for arguments in [
            json!({ "pid": own }),
            json!({ "processId": own.to_string() }),
        ] {
            let words = told(arguments, &flux).processes().unwrap().concat();
            assert!(words.starts_with(&format!("{name} — ")), "{words}");
        }
        let none = told(json!({ "pid": 4_000_000_000_u32 }), &flux).processes();
        assert!(none.unwrap_err().contains("no process 4000000000"));
        for wrong in [
            json!("1234:9229"),
            json!("inspector9229"),
            json!(-1),
            json!([own]),
        ] {
            let words = told(json!({ "processId": wrong }), &flux).processes();
            assert!(words.unwrap_err().contains("number of a process"));
        }
        let unset = told(json!({ "processId": null }), &flux).processes();
        assert_eq!(unset, Ok(Vec::new()));
        assert_eq!(
            told(json!({ "port": 9229 }), &flux).processes(),
            Ok(Vec::new())
        );
    }
}
