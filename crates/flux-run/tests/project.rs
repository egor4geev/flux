use flux_run::*;
use std::fs;
use tempfile::{TempDir, tempdir};

fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = tempdir().unwrap();
    for (name, data) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    dir
}

fn commands(dir: &TempDir) -> Vec<String> {
    let configs = detect_project(dir.path());
    assert_eq!(configs, detect_project(dir.path()));
    let mut ids = std::collections::BTreeSet::new();
    for c in &configs {
        assert!(ids.insert(&c.id) && c.id.starts_with("auto-"));
        assert_eq!(c.source, ConfigSource::Auto);
        assert_eq!(c.cwd.as_deref(), Some("${projectRoot}"));
        assert!(!c.source_label.is_empty());
        resolve_spec(c, dir.path()).unwrap();
    }
    configs.into_iter().map(|c| c.command).collect()
}

#[test]
fn round_trip() {
    let mut c = RunConfig::new_project("proj-1", "\n🐱 \"\\");
    c.command = "my cargo".into();
    c.args = vec!["a b".into(), "".into(), "\t\n\\\"".into()];
    c.pre_launch = Some("cargo check".into());
    c.env = vec![
        ("A.b ''\"".into(), "\n\r\"\\".into()),
        ("C".into(), "".into()),
    ];
    c.language = RunLanguage::JavaScript;
    assert_eq!(
        parse_toml(&render_single_toml_preview(&c)).unwrap().configs,
        [c.clone()]
    );
    let mut b = c.clone();
    b.id = "proj-2".into();
    let both = [c, b];
    assert_eq!(parse_toml(&serialize_toml(&both)).unwrap().configs, both);
}

#[test]
fn invalid_entries() {
    assert!(parse_toml("\n # blank").unwrap().configs.is_empty());
    for text in [
        "[[",
        "[[run]]\nname='x'",
        "[[run]]\nname=' '\ncommand='cmd'",
        "[[run]]\nname='x'\ncommand=''",
    ] {
        assert!(matches!(parse_toml(text), Err(RunError::InvalidToml(_))))
    }
}

#[test]
fn language_inference() {
    use RunLanguage::*;
    for (cmd, lang) in [
        ("cargo run", Rust),
        ("pnpm dev", JavaScript),
        ("uv", Python),
        ("go", Go),
        ("cmake", Cpp),
        ("make", Make),
        ("/bin/bash", Shell),
        ("x", Generic),
    ] {
        let file = parse_toml(&format!("[[run]]\nname='a'\ncommand='{cmd}'")).unwrap();
        assert_eq!(file.configs[0].language, lang);
    }
}

#[test]
fn atomic_project_only() {
    let dir = project(&[("Makefile", "run:")]);
    let root = dir.path();
    let mut c = RunConfig::new_project("proj-1", "demo");
    c.command = "hello".into();
    let mut list = detect_project(root);
    list.push(c.clone());
    save_project_file(root, &list).unwrap();
    assert_eq!(load_all(root)[0], c);
    assert_eq!(load_project_file(root).unwrap().configs, [c.clone()]);
    list[1].name.clear();
    assert!(save_project_file(root, &list).is_err());
    assert_eq!(load_project_file(root).unwrap().configs, [c]);
    save_project_file(root, &[]).unwrap();
    assert!(load_project_file(root).unwrap().configs.is_empty());
    assert_eq!(fs::read_dir(root.join(".flux")).unwrap().count(), 1);
}

#[test]
fn cargo() {
    let dir = project(&[("Cargo.toml", "[package]\nname='app'"), ("src/main.rs", "")]);
    assert_eq!(commands(&dir), ["cargo run --bin app", "cargo test"]);
    let dir = project(&[
        ("Cargo.toml", "[workspace]\nmembers=['crates/*','app']"),
        ("app/Cargo.toml", "[[bin]]\nname='hello'"),
        ("crates/x/Cargo.toml", "[package]\nname='cli'"),
        ("crates/x/src/main.rs", ""),
        ("crates/lib/Cargo.toml", "[package]\nname='lib'"),
    ]);
    assert_eq!(
        commands(&dir),
        [
            "cargo run --bin cli",
            "cargo run --bin hello",
            "cargo test --workspace"
        ]
    );
}

#[test]
fn cargo_offers_what_it_runs_by_default_first() {
    let dir = project(&[
        (
            "Cargo.toml",
            "[package]\nname='app'\ndefault-run='serve'\n[workspace]\nmembers=['crates/*']\n\
             default-members=['crates/z']\nexclude=['crates/old']",
        ),
        ("src/main.rs", ""),
        ("src/bin/serve.rs", ""),
        ("src/bin/admin/main.rs", ""),
        ("crates/a/Cargo.toml", "[package]\nname='a'"),
        ("crates/a/src/main.rs", ""),
        ("crates/old/Cargo.toml", "[package]\nname='old'"),
        ("crates/old/src/main.rs", ""),
        (
            "crates/z/Cargo.toml",
            "[package]\nname='z'\nautobins=false\n[[bin]]\nname='tool'\npath='tool.rs'",
        ),
        ("crates/z/src/main.rs", ""),
    ]);
    let programs = ["serve", "admin", "app", "tool", "a"];
    let mut expected: Vec<_> = programs
        .map(|name| format!("cargo run --bin {name}"))
        .to_vec();
    expected.push("cargo test --workspace".into());
    assert_eq!(commands(&dir), expected);
}

#[test]
fn the_package_manager_is_the_one_the_project_names() {
    let dir = project(&[
        (
            "package.json",
            r#"{"packageManager":"yarn@4.1.0","scripts":{"dev":"x"}}"#,
        ),
        ("package-lock.json", ""),
    ]);
    assert_eq!(commands(&dir), ["yarn run dev"]);
}

#[test]
fn node() {
    for (lock, pm) in [
        ("package-lock.json", "npm"),
        ("pnpm-lock.yaml", "pnpm"),
        ("bun.lock", "bun"),
        ("bun.lockb", "bun"),
        ("yarn.lock", "yarn"),
    ] {
        let dir = project(&[
            (lock, ""),
            (
                "package.json",
                r#"{"scripts":{"dev":"x","test:unit":"x","lint":"x","--bad":"x"}}"#,
            ),
        ]);
        assert_eq!(
            commands(&dir),
            ["dev", "test:unit", "lint"].map(|s| format!("{pm} run {s}"))
        );
        let kinds: Vec<_> = detect_project(dir.path()).iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [RunKind::App, RunKind::Test, RunKind::Script]);
    }
}

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

#[test]
fn python() {
    let dir = project(&[
        ("pyproject.toml", "[project.scripts]\ncli='pkg:main'"),
        ("main.py", ""),
        ("pytest.ini", ""),
    ]);
    assert_eq!(
        commands(&dir),
        [
            "cli".to_string(),
            format!("{PYTHON} main.py"),
            format!("{PYTHON} -m pytest")
        ]
    );
    for source in [
        "setup.cfg",
        "requirements.txt",
        "test_unit.py",
        "tests/test_unit.py",
    ] {
        let python = if cfg!(windows) {
            ".venv/Scripts/python.exe"
        } else {
            ".venv/bin/python"
        };
        let dir = project(&[(source, "pytest"), (python, "")]);
        assert_eq!(commands(&dir), [format!("{python} -m pytest")]);
    }
    // The tests of another language.
    let dir = project(&[("tests/api.rs", ""), ("tests/data/x.py", "")]);
    assert!(commands(&dir).is_empty());
    let dir = project(&[("tests/unit/x_test.py", "")]);
    assert_eq!(commands(&dir), [format!("{PYTHON} -m pytest")]);
}

#[test]
fn go() {
    let dir = project(&[
        ("go.mod", ""),
        ("main.go", ""),
        ("cmd/cli/x.go", ""),
        ("cmd/doc/x", ""),
    ]);
    assert_eq!(
        commands(&dir),
        ["go run .", "go run ./cmd/cli", "go test ./..."]
    );
}

#[test]
fn native() {
    let dir = project(&[
        ("CMakeLists.txt", "ENABLE_TESTING()"),
        (
            "GNUmakefile",
            ".PHONY: run\n\tbad:\nX:=1\nbad value:\ntest:\nrun:\nrun:\na:\nb:\nc:\nd:\ne:\nf:\ng:",
        ),
    ]);
    let cmds = commands(&dir);
    assert_eq!(cmds.len(), 10);
    assert_eq!(
        cmds[..4],
        [
            "cmake --build build",
            "ctest --test-dir build --output-on-failure",
            "make run",
            "make test"
        ]
    );
}

#[test]
fn malformed() {
    let dir = tempdir().unwrap();
    assert!(load_all(dir.path()).is_empty());
    assert!(load_all(&dir.path().join("missing")).is_empty());
    fs::create_dir(dir.path().join(".flux")).unwrap();
    for name in [
        RUN_CONFIG_REL_PATH,
        "package.json",
        "Cargo.toml",
        "pyproject.toml",
    ] {
        fs::write(dir.path().join(name), [255]).unwrap();
    }
    assert!(load_all(dir.path()).is_empty());
    fs::write(dir.path().join("Makefile"), "test:").unwrap();
    assert_eq!(load_all(dir.path()).len(), 1);
}

#[test]
fn resolve() {
    let dir = project(&[("sub/file", "")]);
    let mut c = RunConfig::new_project("", "demo");
    c.command = "tool 'two words'".into();
    for path in ["sub", "${projectRoot}/sub"] {
        c.cwd = Some(path.into());
        let spec = resolve_spec(&c, dir.path()).unwrap();
        assert_eq!(spec.cwd, dir.path().join("sub"));
        assert_eq!(spec.args, ["two words"]);
    }
    c.args = vec!["one two".into()];
    assert_eq!(resolve_spec(&c, dir.path()).unwrap().program, c.command);
    c.cwd = Some("sub/file".into());
    assert!(resolve_spec(&c, dir.path()).is_err());
    c.cwd = None;
    assert!(resolve_spec(&c, &dir.path().join("absent")).is_err());
    for key in ["", "a=b", "a\0"] {
        c.env = vec![(key.into(), "".into())];
        assert!(resolve_spec(&c, dir.path()).is_err());
    }
    for raw in ["", "''", "cmd '", "cmd \""] {
        assert!(split_command_line(raw).is_err())
    }
}

#[test]
fn glob_and_limits() {
    let dir = project(&[
        ("Cargo.toml", "[workspace]\nmembers=['app-*','../other']"),
        ("lib/Cargo.toml", "[[bin]]\nname='aaa'"),
    ]);
    let mut scripts = serde_json::Map::new();
    for n in 0..15 {
        let name = format!("app-{n}");
        let path = dir.path().join(&name);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("Cargo.toml"), format!("[[bin]]\nname='{name}'")).unwrap();
        let cmd = dir.path().join("cmd").join(&name);
        fs::create_dir_all(&cmd).unwrap();
        fs::write(cmd.join("main.go"), "").unwrap();
        scripts.insert(name, "cmd".into());
    }
    scripts.insert("test".into(), "cmd".into());
    fs::write(
        dir.path().join("package.json"),
        serde_json::json!({"scripts":scripts}).to_string(),
    )
    .unwrap();
    fs::write(dir.path().join("go.mod"), "").unwrap();
    let cmds = commands(&dir);
    assert_eq!(cmds.len(), 16 + 10 + 7);
    assert_eq!(cmds[0], "cargo run --bin app-0");
    assert_eq!(cmds[16], "npm run test");
    assert_eq!(cmds[26], "go run ./cmd/app-0");
}

#[test]
fn pytest_script_has_distinct_id() {
    let dir = project(&[
        ("pyproject.toml", "[project.scripts]\npytest='pkg:run'"),
        ("pytest.ini", ""),
    ]);
    let tests = format!("{PYTHON} -m pytest");
    assert_eq!(commands(&dir), ["pytest", tests.as_str()]);
}
