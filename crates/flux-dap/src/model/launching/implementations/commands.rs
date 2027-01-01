//! Which commands run a program that can be debugged, told by their words alone.

use crate::model::launching::python_target;

/// Python's own modules and tools that aren't anybody's program.
const PYTHON_TOOLS: &[&str] = &["pip", "venv", "ensurepip", "virtualenv", "compileall"];

/// What `yarn` does itself, the old one and the new; any other word is a script.
const YARN_CHORES: &[&str] = &[
    "add",
    "audit",
    "autoclean",
    "bin",
    "cache",
    "check",
    "config",
    "constraints",
    "create",
    "dedupe",
    "dlx",
    "explain",
    "generate-lock-entry",
    "global",
    "help",
    "import",
    "info",
    "init",
    "install",
    "licenses",
    "link",
    "list",
    "login",
    "logout",
    "npm",
    "outdated",
    "owner",
    "pack",
    "patch",
    "patch-commit",
    "plugin",
    "policies",
    "publish",
    "rebuild",
    "remove",
    "search",
    "set",
    "stage",
    "tag",
    "team",
    "unlink",
    "unplug",
    "up",
    "upgrade",
    "upgrade-interactive",
    "version",
    "versions",
    "why",
];

/// What `pnpm` does itself; any other word is a script.
const PNPM_CHORES: &[&str] = &[
    "add",
    "audit",
    "bin",
    "cache",
    "config",
    "create",
    "dedupe",
    "deploy",
    "dlx",
    "fetch",
    "help",
    "import",
    "info",
    "init",
    "install",
    "i",
    "licenses",
    "link",
    "list",
    "login",
    "logout",
    "ls",
    "outdated",
    "pack",
    "patch",
    "plugin",
    "prune",
    "publish",
    "rebuild",
    "remove",
    "rm",
    "root",
    "server",
    "set",
    "setup",
    "store",
    "un",
    "uninstall",
    "unlink",
    "up",
    "update",
    "upgrade",
    "upgrade-interactive",
    "version",
    "versions",
    "why",
];

/// Keys of package managers with a value after them.
const NODE_VALUES: &[&str] = &[
    "--prefix",
    "--workspace",
    "-w",
    "--filter",
    "-F",
    "--dir",
    "-C",
    "--cwd",
    "--loglevel",
    "--reporter",
];

/// Whether a command of a program Flux knows starts something to debug: `cargo run` does,
/// `cargo build` doesn't. A program it doesn't know does.
pub(in crate::model::launching) fn runs_something(name: &str, args: &[String]) -> bool {
    let word = |at: usize| args.get(at).map(String::as_str);
    match name {
        "cargo" => cargo_command(args).is_some_and(|at| {
            matches!(args[at].as_str(), "run" | "r" | "test" | "t" | "bench")
                && !own(args)
                    .iter()
                    .any(|arg| ["--no-run", "--list", "--help", "-h"].contains(&arg.as_str()))
        }),
        "go" => {
            let asked = |key: &str| args.iter().any(|arg| arg == key);
            match word(0) {
                Some("run") => args.len() > 1 && !args[1..].iter().any(|arg| arg.contains('@')),
                Some("test") => !["-c", "-list", "-fuzz", "-n"].into_iter().any(asked),
                _ => false,
            }
        }
        "npm" => node_script(args).is_some_and(|at| match args[at].as_str() {
            "run" | "run-script" | "exec" | "x" => at + 1 < args.len(),
            "start" | "test" | "t" | "restart" => true,
            _ => false,
        }),
        // `pnpm -w` is the root of a workspace, and has no value there.
        "pnpm" if args.iter().any(|arg| arg == "-w") => {
            let left = args.iter().filter(|arg| *arg != "-w").cloned();
            runs_something(name, &left.collect::<Vec<_>>())
        }
        "pnpm" | "yarn" => node_script(args).is_some_and(|at| match args[at].as_str() {
            "run" | "exec" | "workspace" => at + 1 < args.len(),
            word if name == "yarn" => !YARN_CHORES.contains(&word),
            word => !PNPM_CHORES.contains(&word),
        }),
        "node" => {
            let printed = [
                "-e",
                "--eval",
                "-p",
                "--print",
                "-v",
                "--version",
                "-h",
                "--help",
            ];
            !args.is_empty() && !(word(0)).is_some_and(|first| printed.contains(&first))
        }
        "npx" | "tsx" | "ts-node" => args.iter().any(|arg| !arg.starts_with('-')),
        "vitest" => !matches!(word(0), Some("list" | "init")),
        "vite" => !matches!(word(0), Some("build" | "optimize")),
        "uv" | "poetry" | "pipenv" | "pdm" => word(0) == Some("run") && args.len() > 1,
        name if is_python(name) => python_runs(args),
        _ => true,
    }
}

/// `python x.py` and `python -m app`; not `python`, `python -c …` and `python -m pip`.
fn python_runs(args: &[String]) -> bool {
    match python_target(args) {
        Some((at, true)) => {
            let module = args[at].split('.').next().unwrap_or_default();
            !PYTHON_TOOLS.contains(&module)
        }
        Some((_, false)) => true,
        None => false,
    }
}

/// `python`, `python3`, `python3.12`, `pythonw`; `py` is the launcher of Windows.
pub(crate) fn is_python(name: &str) -> bool {
    let version = |rest: &str| rest.chars().all(|c| c.is_ascii_digit() || c == '.');
    ["py", "pythonw"].contains(&name) || name.strip_prefix("python").is_some_and(version)
}

/// The arguments of the program itself, before a `--`.
pub(crate) fn own(args: &[String]) -> &[String] {
    let end = args.iter().position(|arg| arg == "--");
    &args[..end.unwrap_or(args.len())]
}

/// Where cargo is told what to do: after its own keys and `+nightly`.
pub(crate) fn cargo_command(args: &[String]) -> Option<usize> {
    first_word(own(args), &["--color", "--config", "-C", "-Z"])
}

/// Where a package manager is told what to do.
pub(crate) fn node_script(args: &[String]) -> Option<usize> {
    first_word(own(args), NODE_VALUES)
}

/// The first argument that is neither a key nor the value of one of `with_value`.
pub(crate) fn first_word(args: &[String], with_value: &[&str]) -> Option<usize> {
    let mut value = false;
    args.iter().position(|arg| {
        if std::mem::take(&mut value) {
            return false;
        }
        value = with_value.contains(&arg.as_str());
        !arg.starts_with(['-', '+'])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_runs_something_or_only_prepares_it() {
        for (command, runs) in [
            ("cargo run", true),
            ("cargo +nightly r --release -p app -- build", true),
            ("cargo --color always test parser", true),
            ("cargo --config test build", false),
            ("cargo bench", true),
            ("cargo test --no-run", false),
            ("cargo test -- --help", true),
            ("cargo build", false),
            ("cargo clippy -- run", false),
            ("cargo", false),
            ("go run .", true),
            ("go run", false),
            ("go run example.com/tool@latest", false),
            ("go test ./...", true),
            ("go test -c", false),
            ("go build ./...", false),
            ("npm run dev", true),
            ("npm run", false),
            ("npm start", true),
            ("npm --prefix web run dev", true),
            ("npm install", false),
            ("npm ci", false),
            ("pnpm dev", true),
            ("pnpm --filter site dev", true),
            ("pnpm install", false),
            ("pnpm", false),
            ("yarn", false),
            ("yarn build", true),
            ("yarn add left-pad", false),
            ("yarn server", true),
            ("yarn deploy", true),
            ("yarn setup", true),
            ("yarn up", false),
            ("pnpm server start", false),
            ("pnpm setup", false),
            ("pnpm -w dev", true),
            ("pnpm -w install", false),
            ("yarn workspace site dev", true),
            ("node server.js", true),
            ("node --test", true),
            ("node -e 1", false),
            ("node", false),
            ("npx vitest run", true),
            ("npx", false),
            ("tsx src/main.ts", true),
            ("vitest", true),
            ("vite build", false),
            ("python3 main.py", true),
            ("python3.12 -u -X dev main.py", true),
            ("python -m http.server", true),
            ("python -m pip install x", false),
            ("python -m venv .venv", false),
            ("python -c print()", false),
            ("python", false),
            ("py -3.11 main.py", true),
            ("uv run main.py", true),
            ("uv sync", false),
            ("poetry run", false),
            ("pdm run serve", true),
            ("pytest", true),
            ("php index.php", true),
        ] {
            let (program, args) = flux_run::split_command_line(command).unwrap();
            assert_eq!(runs_something(&program, &args), runs, "{command}");
        }
    }
}
