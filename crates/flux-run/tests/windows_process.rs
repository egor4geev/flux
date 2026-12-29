#![cfg(windows)]

use flux_run::{RunError, terminal_command};
use std::process::{Command, Output};

fn execute((program, args): (String, Vec<String>)) -> Output {
    Command::new(program).args(args).output().unwrap()
}

#[test]
fn batch_arguments_and_missing_script() {
    let dir = tempfile::Builder::new()
        .prefix("flux run ")
        .tempdir()
        .unwrap();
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
        terminal_command(program, &["& echo PWNED > marker.txt".into()], cwd),
        Err(RunError::InvalidCommandSyntax(_))
    ));
    assert!(!cwd.join("marker.txt").exists());
    std::fs::remove_file(&helper).unwrap();
    let missing = execute(terminal_command(program, &[], cwd).unwrap());
    assert!(!missing.status.success(), "{missing:?}");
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
