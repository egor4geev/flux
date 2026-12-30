use std::path::Path;

use flux_run::{ConfigSource, RunConfig};

use crate::run::model::toolbar::{
    ConfigBook, ConfigFault, EditingTarget, EditorSnapshot, load_editor_snapshot, write_configs,
};

use EditingTarget::{AutoCopy, NewDraft, SavedProject};

fn config(id: &str, name: &str, command: &str) -> RunConfig {
    let mut config = RunConfig::new_project(id, name);
    config.command = command.into();
    config
}

fn blank() -> RunConfig {
    RunConfig::new_project("", "New")
}

/// Two saved ones, one found in the project.
fn book(root: &Path, edited: Option<RunConfig>) -> ConfigBook {
    let saved = [
        config("", "Server", "cargo run"),
        config("", "Client", "npm start"),
    ];
    flux_run::save_project_file(root, &saved).unwrap();
    let mut snapshot = load_editor_snapshot(root);
    snapshot.auto_configs = vec![config("auto-1", "cargo test", "cargo test")];
    ConfigBook::new(snapshot, edited, blank)
}

fn change(book: &mut ConfigBook, target: EditingTarget, name: &str, command: &str) {
    book.select(target);
    let mut form = book.form().unwrap();
    form.name = name.into();
    form.command = command.into();
    book.keep(form);
}

fn on_disk(root: &Path) -> Vec<(String, String)> {
    let file = flux_run::load_project_file(root).unwrap();
    let configs = file.configs.into_iter();
    configs.map(|it| (it.name, it.command)).collect()
}

fn pair(name: &str, command: &str) -> (String, String) {
    (name.into(), command.into())
}

#[test]
fn a_mark_starts_with_what_was_saved_under_its_name_or_a_new_one() {
    let start = |edited: Option<RunConfig>| {
        let snapshot = EditorSnapshot {
            baseline_raw: None,
            saved_project: vec![
                config("proj-1", "Server", "a"),
                config("proj-2", "reads", "b"),
            ],
            auto_configs: vec![config("auto-1", "cargo run", "c")],
            load_error: None,
        };
        let book = ConfigBook::new(snapshot, edited, blank);
        let name = book.name(book.current()).to_string();
        (book.current(), name)
    };
    let expected = |target, name: &str| (target, name.to_string());
    let edited = |id: &str, name: &str| Some(config(id, name, "d"));
    let mark = |name: &str, command: &str| {
        Some(RunConfig {
            source: ConfigSource::Auto,
            ..config(&format!("mark-{name}"), name, command)
        })
    };
    assert_eq!(
        start(mark("reads", "b")),
        expected(SavedProject(1), "reads")
    );
    // Another file has a test of the same name.
    assert_eq!(start(mark("reads", "b2")), expected(NewDraft(0), "reads"));
    let elsewhere = mark("reads", "b").map(|mark| RunConfig {
        cwd: Some("${projectRoot}/web".into()),
        ..mark
    });
    assert_eq!(start(elsewhere), expected(NewDraft(0), "reads"));
    // The same command in words of its own.
    let mut words = mark("reads", "b").unwrap();
    words.cwd = None;
    assert_eq!(start(Some(words)), expected(SavedProject(1), "reads"));
    // In the list it goes by its own name.
    assert_eq!(start(mark("writes", "d")), expected(NewDraft(0), "writes"));
    assert_eq!(
        start(edited("auto-1", "cargo run")),
        expected(AutoCopy(0), "cargo run")
    );
    // Another one has taken its place in the file.
    assert_eq!(
        start(edited("proj-1", "reads")),
        expected(SavedProject(1), "reads")
    );
    assert_eq!(start(None), expected(SavedProject(0), "Server"));
}

#[test]
fn a_mark_finds_its_configuration_with_arguments_added_to_it() {
    let start = |saved: &[&str], mark: &str| {
        let saved = saved.iter().zip(1..);
        let saved = saved.map(|(command, at)| config(&format!("proj-{at}"), "reads", command));
        let snapshot = EditorSnapshot {
            baseline_raw: None,
            saved_project: saved.collect(),
            auto_configs: Vec::new(),
            load_error: None,
        };
        let mark = RunConfig {
            source: ConfigSource::Auto,
            ..config("mark-reads", "reads", mark)
        };
        ConfigBook::new(snapshot, Some(mark), blank).current()
    };
    let mark = "cargo test --lib a::reads";
    let release = "cargo test --release --lib a::reads -- --nocapture";
    assert_eq!(start(&[release], mark), SavedProject(0));
    // As it was goes first, wherever it stands.
    assert_eq!(start(&[release, mark], mark), SavedProject(1));
    // The tests of other files, and what lost an argument of the mark.
    let others = ["cargo test --lib b::reads", "cargo test a::reads", "cargo"];
    assert_eq!(start(&others, mark), NewDraft(0));
}

#[test]
fn changes_wait_while_another_configuration_is_in_the_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = book(dir.path(), None);
    assert!(!book.has_changes() && book.write().unwrap().is_none());
    change(
        &mut book,
        SavedProject(0),
        "Server 2",
        "cargo run --release",
    );
    book.select(SavedProject(1));
    assert_eq!(book.form().unwrap().name, "Client");
    assert!(book.is_changed(SavedProject(0)) && !book.is_changed(SavedProject(1)));
    assert_eq!(book.name(SavedProject(0)), "Server 2");
    book.select(SavedProject(0));
    assert_eq!(book.form().unwrap().command, "cargo run --release");
    // Typed back, it is no change.
    change(&mut book, SavedProject(0), "Server", "cargo run ");
    assert!(!book.has_changes());
}

#[test]
fn all_the_changes_are_saved_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = book(
        dir.path(),
        Some(config("mark-1", "reads", "cargo test reads")),
    );
    assert!(!book.has_changes(), "it only came");
    change(&mut book, SavedProject(0), "Server 2", "cargo run");
    change(&mut book, AutoCopy(0), "All tests", "cargo test --all");
    change(
        &mut book,
        NewDraft(0),
        "reads",
        "cargo test reads -- --nocapture",
    );
    book.start_draft(blank());
    assert_eq!(book.current(), NewDraft(1));
    change(&mut book, NewDraft(1), "Lint", "cargo clippy");
    assert_eq!(
        book.unsaved_names(),
        ["Server 2", "reads", "Lint", "All tests"]
    );
    let write = book.write().unwrap().unwrap();
    let written = write_configs(dir.path(), write).unwrap();
    assert_eq!(
        on_disk(dir.path()),
        [
            pair("Server 2", "cargo run"),
            pair("Client", "npm start"),
            pair("reads", "cargo test reads -- --nocapture"),
            pair("Lint", "cargo clippy"),
            pair("All tests", "cargo test --all"),
        ]
    );
    assert_eq!(written.selected_id.as_deref(), Some("proj-4"));
    let moved: Vec<_> = written
        .moved
        .iter()
        .map(|it| (it.was.id.as_str(), it.now.id.as_str(), it.now.name.as_str()))
        .collect();
    assert_eq!(
        moved,
        [
            ("proj-1", "proj-1", "Server 2"),
            ("proj-2", "proj-2", "Client"),
            ("mark-1", "proj-3", "reads"),
            ("", "proj-4", "Lint"),
            ("auto-1", "proj-5", "All tests"),
        ]
    );
    // The window may stay: another one kept Flux from closing.
    book.written(&written);
    assert!(!book.has_changes());
    assert_eq!(book.current(), SavedProject(3));
    assert!(write_configs(dir.path(), book.write_without(4)).is_ok());
}

#[test]
fn one_that_cant_be_saved_stops_the_rest_and_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = book(dir.path(), None);
    change(&mut book, SavedProject(0), "Server 2", "cargo run");
    change(&mut book, SavedProject(1), "Client", "npm 'start");
    book.select(SavedProject(0));
    let fault = book.write().err();
    assert_eq!(fault, Some((SavedProject(1), ConfigFault::BadCommand)));
    assert_eq!(on_disk(dir.path())[0], pair("Server", "cargo run"));
}

#[test]
fn what_is_new_in_the_form_is_saved_without_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = book(
        dir.path(),
        Some(config("auto-1", "cargo test", "cargo test")),
    );
    let write = book.write().unwrap().unwrap();
    assert_eq!(write.entries.len(), 3);
    // Only looked at, it stays out of the file.
    change(&mut book, SavedProject(0), "Server 2", "cargo run");
    book.select(AutoCopy(0));
    let write = book.write().unwrap().unwrap();
    assert_eq!(write.entries.len(), 2);
    assert_eq!(write.select.as_deref(), Some("auto-1"));
    book.start_draft(blank());
    let fault = book.write().err();
    assert_eq!(fault, Some((NewDraft(0), ConfigFault::NoCommand)));
}

#[test]
fn a_new_one_is_not_made_twice_and_goes_without_a_trace() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = book(dir.path(), None);
    book.start_draft(blank());
    book.start_draft(blank());
    assert_eq!(book.drafts().count(), 1);
    change(&mut book, NewDraft(0), "One", "one");
    book.start_draft(blank());
    change(&mut book, NewDraft(1), "Two", "two");
    book.drop_draft(0, blank);
    assert_eq!(book.unsaved_names(), ["Two"]);
    assert_eq!(book.current(), SavedProject(0));
}

#[test]
fn a_deleted_one_leaves_the_changes_of_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = book(dir.path(), None);
    change(&mut book, SavedProject(1), "Client 2", "npm start");
    book.select(SavedProject(0));
    let written = write_configs(dir.path(), book.write_without(0)).unwrap();
    book.deleted(0, &written, blank);
    assert_eq!(on_disk(dir.path()), [pair("Client", "npm start")]);
    assert_eq!(written.moved.len(), 1);
    assert_eq!(written.moved[0].was.id, "proj-2");
    assert_eq!(written.moved[0].now.id, "proj-1");
    assert_eq!(book.unsaved_names(), ["Client 2"]);
    // The file is the one the window knows: the rest is saved over it.
    book.select(SavedProject(0));
    write_configs(dir.path(), book.write().unwrap().unwrap()).unwrap();
    assert_eq!(on_disk(dir.path()), [pair("Client 2", "npm start")]);
}

#[test]
fn what_came_from_a_mark_is_saved_whichever_is_in_the_form() {
    let dir = tempfile::tempdir().unwrap();
    let mark = config("mark-1", "reads", "cargo test reads");
    let mut book = book(dir.path(), Some(mark));
    book.select(SavedProject(1));
    // Only looked at, it holds nobody up; Save is what it was opened for.
    assert!(!book.has_changes());
    assert_eq!(book.unsaved_names(), ["reads"]);
    change(&mut book, SavedProject(0), "Server 2", "cargo run");
    assert!(book.has_changes());
    assert_eq!(book.unsaved_names(), ["Server 2", "reads"]);
    let written = write_configs(dir.path(), book.write().unwrap().unwrap()).unwrap();
    assert_eq!(on_disk(dir.path())[2], pair("reads", "cargo test reads"));
    assert_eq!(on_disk(dir.path())[0], pair("Server 2", "cargo run"));
    assert_eq!(written.selected_id.as_deref(), Some("proj-1"));
}
