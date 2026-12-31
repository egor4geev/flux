use flux_lsp::Install;
use serde_json::{Value, json};

use crate::api::{AdapterOrigin, DebugAdapter, StartKind};

/// The adapters Flux debugs with out of the box. `arguments` are what every session is told: what a
/// command runs is added when it is taken apart (`services/preparing`).
pub(in crate::model::adapters) fn built_in() -> Vec<DebugAdapter> {
    vec![js_debug(), debugpy(), codelldb(), delve()]
}

fn js_debug() -> DebugAdapter {
    let archive = Install::GitHubArchive {
        repo: "microsoft/vscode-js-debug".into(),
        assets: pairs(&[("any", "js-debug-dap-{tag}.tar.gz")]),
        entry: "js-debug/src/dapDebugServer.js".into(),
    };
    DebugAdapter {
        languages: owned(&["javascript", "typescript"]),
        programs: owned(&[
            "node",
            "npm",
            "npx",
            "pnpm",
            "yarn",
            "tsx",
            "ts-node",
            "ts-node-dev",
            "nodemon",
            "vitest",
            "jest",
            "mocha",
            "ava",
            "vite",
            "astro",
            "next",
            "nuxt",
            "nuxi",
            "ng",
            "nest",
            "react-scripts",
            "vue-cli-service",
            "webpack",
            "webpack-dev-server",
            "parcel",
        ]),
        extensions: owned(&[
            "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "vue", "svelte", "astro",
        ]),
        command: "node".into(),
        args: owned(&[
            "{adapter-dir}/js-debug/src/dapDebugServer.js",
            "{port}",
            "127.0.0.1",
        ]),
        arguments: json!({
            "type": "pwa-node",
            "console": "internalConsole",
            "outputCapture": "std",
            "autoAttachChildProcesses": true,
            "skipFiles": ["<node_internals>/**"],
            // Where compiled code is looked for: a breakpoint in its source has to be found in it
            // before it runs.
            "__workspaceFolder": "{root}",
            "outFiles": ["{root}/**/*.(m|c|)js", "!**/node_modules/**"],
            // npm is debugged on the way to its script, and has no sources of its own.
            "resolveSourceMapLocations": ["**", "!**/node_modules/**"],
        }),
        ..adapter("js-debug", "JavaScript · js-debug", archive)
    }
}

fn debugpy() -> DebugAdapter {
    let package = Install::PyPi {
        package: "debugpy".into(),
        entry: "debugpy/adapter".into(),
    };
    DebugAdapter {
        languages: owned(&["python"]),
        programs: owned(&[
            "python",
            "python3",
            "py",
            "uv",
            "poetry",
            "pipenv",
            "pdm",
            "pytest",
            "py.test",
            "uvicorn",
            "hypercorn",
            "gunicorn",
            "flask",
            "fastapi",
            "django-admin",
            "celery",
            "streamlit",
        ]),
        extensions: owned(&["py", "pyw"]),
        command: "python3".into(),
        args: owned(&[
            "{adapter-dir}/debugpy/adapter",
            "--host",
            "127.0.0.1",
            "--port",
            "{port}",
        ]),
        arguments: json!({
            "type": "python",
            "console": "internalConsole",
            "justMyCode": true,
            "subProcess": true,
            "redirectOutput": true,
        }),
        ..adapter("debugpy", "Python · debugpy", package)
    }
}

fn codelldb() -> DebugAdapter {
    let archive = Install::GitHubArchive {
        repo: "vadimcn/codelldb".into(),
        assets: pairs(&[
            ("macos-aarch64", "codelldb-darwin-arm64.vsix"),
            ("macos-x86_64", "codelldb-darwin-x64.vsix"),
            ("windows-x86_64", "codelldb-win32-x64.vsix"),
            ("linux-x86_64", "codelldb-linux-x64.vsix"),
            ("linux-aarch64", "codelldb-linux-arm64.vsix"),
        ]),
        entry: "extension/adapter/codelldb".into(),
    };
    DebugAdapter {
        languages: owned(&["rust", "c", "cpp"]),
        // And every program that is a file of the project: `./build/app`.
        programs: owned(&["cargo"]),
        extensions: owned(&[
            "rs", "c", "h", "cc", "cpp", "cxx", "c++", "hh", "hpp", "hxx", "m", "mm",
        ]),
        command: "{adapter-dir}/extension/adapter/codelldb".into(),
        // What is typed in the console is an expression, as with the others.
        args: owned(&[
            "--port",
            "{port}",
            "--settings",
            r#"{"consoleMode":"evaluate"}"#,
        ]),
        arguments: json!({
            "type": "lldb",
            "terminal": "console",
            // A program that reads its input would wait forever. On Windows it has the adapter's own,
            // which is empty.
            "preRunCommands": match cfg!(windows) {
                true => json!([]),
                false => json!(["settings set target.input-path /dev/null"]),
            },
        }),
        ..adapter("codelldb", "Rust, C, C++ · CodeLLDB", archive)
    }
}

fn delve() -> DebugAdapter {
    let archive = Install::GitHubArchive {
        repo: "go-delve/delve".into(),
        assets: pairs(&[
            ("macos-aarch64", "dlv_{version}_darwin_arm64.tar.gz"),
            ("macos-x86_64", "dlv_{version}_darwin_amd64.tar.gz"),
            ("windows-x86_64", "dlv_{version}_windows_amd64.zip"),
            ("linux-x86_64", "dlv_{version}_linux_amd64.tar.gz"),
            ("linux-aarch64", "dlv_{version}_linux_arm64.tar.gz"),
        ]),
        entry: "dlv".into(),
    };
    DebugAdapter {
        languages: owned(&["go"]),
        programs: owned(&["go"]),
        extensions: owned(&["go"]),
        command: "dlv".into(),
        args: owned(&[
            "dap",
            "--listen=127.0.0.1:{port}",
            "--check-go-version=false",
        ]),
        arguments: json!({ "outputMode": "remote", "hideSystemGoroutines": true }),
        ..adapter("delve", "Go · Delve", archive)
    }
}

fn adapter(id: &str, name: &str, install: Install) -> DebugAdapter {
    DebugAdapter {
        id: id.into(),
        name: name.into(),
        languages: Vec::new(),
        programs: Vec::new(),
        extensions: Vec::new(),
        command: String::new(),
        args: Vec::new(),
        env: Default::default(),
        install: Some(install),
        start: StartKind::Launch,
        arguments: Value::Null,
        origin: AdapterOrigin::Flux,
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn pairs<T: FromIterator<(String, String)>>(names: &[(&str, &str)]) -> T {
    let pairs = names.iter();
    pairs
        .map(|(key, name)| (key.to_string(), name.to_string()))
        .collect()
}
