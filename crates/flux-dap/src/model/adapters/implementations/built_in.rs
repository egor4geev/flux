use serde_json::Value;

use crate::api::{AdapterOrigin, DebugAdapter, StartKind};

/// The adapters Flux debugs with out of the box.
pub(in crate::model::adapters) fn built_in() -> Vec<DebugAdapter> {
    vec![
        adapter(
            ("js-debug", "JavaScript · js-debug"),
            "node",
            &["javascript", "typescript"],
            &[
                "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "vue", "svelte", "astro",
            ],
        ),
        adapter(
            ("debugpy", "Python · debugpy"),
            "python3",
            &["python"],
            &["py", "pyw"],
        ),
        adapter(
            ("codelldb", "Rust, C, C++ · CodeLLDB"),
            "codelldb",
            &["rust", "c", "cpp"],
            &[
                "rs", "c", "h", "cc", "cpp", "cxx", "c++", "hh", "hpp", "hxx", "m", "mm",
            ],
        ),
        adapter(("delve", "Go · Delve"), "dlv", &["go"], &["go"]),
    ]
}

fn adapter(
    (id, name): (&str, &str),
    command: &str,
    languages: &[&str],
    extensions: &[&str],
) -> DebugAdapter {
    let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    DebugAdapter {
        id: id.into(),
        name: name.into(),
        languages: owned(languages),
        programs: Vec::new(),
        extensions: owned(extensions),
        command: command.into(),
        args: Vec::new(),
        env: Default::default(),
        install: None,
        start: StartKind::Launch,
        arguments: Value::Null,
        origin: AdapterOrigin::Flux,
    }
}
