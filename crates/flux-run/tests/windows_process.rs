#![cfg(windows)]

use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use flux_platform::process::test_wait;
use flux_run::{RunConfig, RunError, resolve_spec, terminal_command};
use flux_term::{Terminal, TerminalEvent, TerminalOptions};
use futures::channel::mpsc;
use futures::executor::block_on;
use futures::{SinkExt, StreamExt};

fn execute((program, args): (String, Vec<String>)) -> Output {
    Command::new(program).args(args).output().unwrap()
}

/// Runs the command in a real ConPTY, as the run panel does; its exit code.
fn in_terminal(command: (String, Vec<String>), cwd: &Path) -> Option<i32> {
    let options = TerminalOptions {
        command: Some(command),
        cwd: Some(cwd.to_path_buf()),
        ..TerminalOptions::default()
    };
    let (terminal, mut events) = Terminal::spawn(options).unwrap();
    let (mut sender, mut code) = mpsc::channel(1);
    std::thread::spawn(move || {
        block_on(async {
            while let Some(event) = events.next().await {
                if let TerminalEvent::Exit(code) = event {
                    let _ = sender.send(code).await;
                    return;
                }
            }
        })
    });
    let deadline = Instant::now() + test_wait(Duration::from_secs(20));
    loop {
        if let Ok(code) = code.try_recv() {
            drop(terminal);
            return code;
        }
        assert!(Instant::now() < deadline, "the program didn't end");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Folders with a space, as in `C:\Users\First Last`.
fn folder() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("flux run ")
        .tempdir()
        .unwrap()
}

#[test]
fn batch_arguments_and_missing_script() {
    let dir = folder();
    let cwd = dir.path();
    let helper = cwd.join("print args.cmd");
    std::fs::write(
        &helper,
        "@echo off\r\necho [%~1][%~2][%~3][%~4]\r\nexit /b 0\r\n",
    )
    .unwrap();
    let program = helper.to_str().unwrap();
    let args = ["a b", "--flag=val", "", "https://example.org/?q=test"].map(String::from);
    let output = execute(terminal_command(program, &args, cwd).unwrap());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "[a b][--flag=val][][https://example.org/?q=test]"
    );
    assert!(matches!(
        terminal_command(program, &["a\r\necho b".into()], cwd),
        Err(RunError::InvalidCommandSyntax(_))
    ));
    std::fs::remove_file(&helper).unwrap();
    let missing = execute(terminal_command(program, &[], cwd).unwrap());
    assert!(!missing.status.success(), "{missing:?}");
}

/// `%*` is what `npm.cmd` and its like give to the program: `cmd.exe` reads the line again there.
#[test]
fn batch_arguments_keep_the_signs_of_cmd() {
    let dir = folder();
    let cwd = dir.path();
    std::fs::write(
        cwd.join("print.cmd"),
        "@echo off\r\nif \"%1\"==\"release\" echo plain\r\necho %*\r\nexit /b 0\r\n",
    )
    .unwrap();
    let args = [
        "release",
        "?a=1&b=2",
        "& echo PWNED > marker.txt",
        "a|b<c>d^e(f)!",
        "%PATH%",
        "100%",
        r#"say "x" & echo y"#,
        r"C:\out dir\",
    ]
    .map(String::from);
    let output = execute(terminal_command(r".\print.cmd", &args, cwd).unwrap());
    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    assert_eq!(
        printed.trim(),
        "plain\n\
         release \"?a=1&b=2\" \"& echo PWNED > marker.txt\" \"a|b<c>d^e(f)!\" \"%PATH%\" \"100%\" \
         \"say \"\"x\"\" & echo y\" \"C:\\out dir\\\\\""
    );
    assert!(!cwd.join("marker.txt").exists());
}

#[test]
fn relative_batch_path_uses_project_directory() {
    let project = tempfile::tempdir().unwrap();
    let cwd = project.path();
    assert_ne!(std::env::current_dir().unwrap(), cwd);
    std::fs::create_dir(cwd.join("sub")).unwrap();
    std::fs::write(
        cwd.join(r"sub\helper.cmd"),
        "@echo project-helper\r\n@exit /b 0\r\n",
    )
    .unwrap();
    // Inherit the test process directory to require an absolute path.
    let output = execute(terminal_command(r"sub\helper.cmd", &[], cwd).unwrap());
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "project-helper"
    );
}

#[test]
fn a_batch_file_runs_in_a_terminal() {
    let dir = folder();
    let cwd = dir.path();
    std::fs::write(
        cwd.join("build.cmd"),
        "@echo off\r\n>out.txt echo %*\r\nexit /b 7\r\n",
    )
    .unwrap();
    let args = ["a b", "?a=1&b=2", "plain"].map(String::from);
    let command = terminal_command("./build.cmd", &args, cwd).unwrap();
    assert_eq!(in_terminal(command, cwd), Some(7));
    let printed = std::fs::read_to_string(cwd.join("out.txt")).unwrap();
    assert_eq!(printed.trim(), r#""a b" "?a=1&b=2" plain"#);
}

/// The tests are started without a terminal, by the resolved command itself.
#[test]
fn a_relative_program_is_looked_for_in_its_folder() {
    let dir = folder();
    let mut config = RunConfig::new_project("proj-1", "Tests");
    config.command = ".venv/Scripts/python.exe -m pytest".into();
    config.pre_launch = Some("npm ci".into());
    let spec = resolve_spec(&config, dir.path()).unwrap();
    let program = Path::new(&spec.program);
    assert!(program.is_absolute(), "{program:?}");
    assert_eq!(program, dir.path().join(r".venv\Scripts\python.exe"));
    assert_eq!(spec.pre_launch.unwrap().0, "npm");
}

/// Not a test by itself: the program the next one starts is this file's own.
#[test]
#[ignore = "started by a_relative_program_runs_in_a_terminal"]
fn child_says_where_it_runs() {
    std::fs::write("child.txt", "ran").unwrap();
}

#[test]
fn a_relative_program_runs_in_a_terminal() {
    let dir = folder();
    let cwd = dir.path();
    std::fs::create_dir(cwd.join("my tools")).unwrap();
    std::fs::copy(
        std::env::current_exe().unwrap(),
        cwd.join(r"my tools\child.exe"),
    )
    .unwrap();
    let args = ["--ignored", "--exact", "child_says_where_it_runs"].map(String::from);
    let command = terminal_command("my tools/child.exe", &args, cwd).unwrap();
    assert_eq!(in_terminal(command, cwd), Some(0));
    let said = std::fs::read_to_string(cwd.join("child.txt")).unwrap();
    assert_eq!(said, "ran");
}
