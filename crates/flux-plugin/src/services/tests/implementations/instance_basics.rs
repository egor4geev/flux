//! The runtime's basics against the probe: commands, documents, limits, storage, settings.

use std::time::{Duration, Instant};

use futures::channel::mpsc::TryRecvError;
use serde_json::{Map, json};

use crate::api::events::Event;
use crate::api::types::EditorInfo;
use crate::registry::{PluginSource, load_dir};
use crate::runtime::{EditorCall, EditorReply, HostCall, MessageKind};
use crate::tests::{Probe, palette, probe, start, start_in, temp_dir, unique_probe};

#[test]
fn starts_runs_commands_and_logs_its_output() {
    let Some(entry) = probe("test.hello", "none") else {
        return;
    };
    let mut probe = start(entry, None, Map::new());
    assert_eq!(probe.run("hello"), "hello");
    let log = probe.log_text();
    assert!(log.contains("probe: activated"), "{log}");
    assert!(log.contains("probe: on stderr"), "{log}");
}

#[test]
fn asks_the_window_about_documents() {
    let Some(entry) = probe("test.echo", "none") else {
        return;
    };
    let mut probe = start(entry, None, Map::new());
    probe.instance.run_command("echo", palette());
    let info = EditorInfo {
        id: 7,
        path: Some("/tmp/main.rs".into()),
        language: "Rust".into(),
        modified: false,
    };
    match probe.next() {
        MessageKind::Call(HostCall::Editor {
            call: EditorCall::Active,
            reply,
        }) => reply.send(EditorReply::Editor(Some(info))).unwrap(),
        other => panic!("expected an editor call, got {other:?}"),
    }
    match probe.next() {
        MessageKind::Call(HostCall::Editor {
            call: EditorCall::Text(7),
            reply,
        }) => reply
            .send(EditorReply::Text(Some("fn main() {}".into())))
            .unwrap(),
        other => panic!("expected the text call, got {other:?}"),
    }
    assert_eq!(probe.notification(), "text: fn main() {}");
}

#[test]
fn a_panic_stops_the_plugin() {
    let Some(entry) = probe("test.panic", "none") else {
        return;
    };
    let mut probe = start(entry, None, Map::new());
    probe.instance.run_command("panic", palette());
    let (error, details) = probe.stopped();
    assert_eq!(error, "panicked: boom 42");
    assert!(details.contains("boom 42"), "{details}");
    assert!(details.contains("wasm backtrace"), "{details}");
}

#[test]
fn an_endless_call_is_stopped_by_the_time_limit() {
    let Some(entry) = probe("test.spin", "none") else {
        return;
    };
    crate::runtime::test_limits()
        .lock()
        .unwrap()
        .insert("test.spin".into(), Duration::from_millis(300));
    let mut probe = start(entry, None, Map::new());
    let started = Instant::now();
    probe.instance.run_command("spin", palette());
    let (error, _) = probe.stopped();
    assert_eq!(error, "took longer than 300 ms");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn running_out_of_memory_stops_the_plugin() {
    let Some(entry) = probe("test.oom", "none") else {
        return;
    };
    let mut probe = start(entry, None, Map::new());
    probe.instance.run_command("oom", palette());
    let (error, _) = probe.stopped();
    assert_eq!(error, "ran out of memory (512 MB)");
}

/// A running plugin is in the memory report's registry with its linear memory and code, and
/// leaves it when it stops.
#[test]
fn a_running_plugin_reports_its_memory() {
    let Some(entry) = unique_probe("test.memory-report", "none") else {
        return;
    };
    let mut probe = start(entry, None, Map::new());
    assert_eq!(probe.run("hello"), "hello");
    let listed = || {
        crate::memory::snapshot()
            .into_iter()
            .filter(|store| &*store.id == "test.memory-report")
            .collect::<Vec<_>>()
    };
    let stores = listed();
    assert_eq!(stores.len(), 1, "{stores:?}");
    assert!(stores[0].memory >= 64 << 10, "{stores:?}");
    assert_eq!(stores[0].peak, stores[0].memory);
    assert!(stores[0].code > 0, "{stores:?}");
    assert!(probe.instance.stop_and_wait(Duration::from_secs(5)));
    assert!(listed().is_empty());
}

#[test]
fn searches_the_project_it_may_read() {
    let project = temp_dir("search-project");
    std::fs::write(project.join("a.rs"), "fn main() {}\n// TODO: x\n").unwrap();
    std::fs::create_dir_all(project.join("sub")).unwrap();
    std::fs::write(project.join("sub/b.txt"), "TODO first\n").unwrap();
    let Some(entry) = probe("test.search", "read") else {
        return;
    };
    let mut reader = start(entry, Some(project.clone()), Map::new());
    assert_eq!(
        reader.run("search"),
        "found: a.rs:1:[(3, 7)] sub/b.txt:0:[(0, 4)]"
    );
    let Some(entry) = probe("test.search-none", "none") else {
        return;
    };
    let mut stranger = start(entry, Some(project), Map::new());
    let title = stranger.run("search");
    assert!(
        title.starts_with("search failed: The plugin may not read"),
        "{title}"
    );
}

#[test]
fn the_project_is_closed_without_the_permission() {
    let project = temp_dir("sandbox-project");
    std::fs::write(project.join("notes.txt"), "secret\n").unwrap();
    let (Some(closed), Some(open)) = (probe("test.closed", "none"), probe("test.open", "read"))
    else {
        return;
    };
    let mut without = start(closed, Some(project.clone()), Map::new());
    let title = without.run("read-project");
    assert!(title.starts_with("can't read:"), "{title}");
    assert_eq!(without.run("write-data"), "wrote data");
    let mut with = start(open, Some(project), Map::new());
    assert_eq!(with.run("read-project"), "read: secret");
}

#[test]
fn storage_outlives_the_instance() {
    let Some(entry) = probe("test.storage", "none") else {
        return;
    };
    let mut first = start(entry.clone(), None, Map::new());
    first.instance.run_command("store", palette());
    assert_eq!(first.run("load"), "stored: hi there");
    drop(first);
    let mut second = start(entry, None, Map::new());
    assert_eq!(second.run("load"), "stored: hi there");
}

#[test]
fn settings_and_translations() {
    let Some(entry) = probe("test.settings", "none") else {
        return;
    };
    let mut probe = start_in(entry, None, Map::new(), "ru");
    assert_eq!(probe.run("setting"), "setting: hello from the manifest");
    assert_eq!(probe.run("translate"), "Привет");
    let settings = Map::from_iter([("greeting".to_string(), json!("hey"))]);
    probe.instance.set_settings(settings);
    probe.instance.send_event(Event::SettingsChanged);
    assert_eq!(probe.notification(), "settings changed");
    assert_eq!(probe.run("setting"), "setting: hey");
}

#[test]
fn a_new_project_root_restarts_a_plugin_with_access() {
    let first = temp_dir("root-a");
    std::fs::write(first.join("notes.txt"), "first\n").unwrap();
    let second = temp_dir("root-b");
    std::fs::write(second.join("notes.txt"), "second\n").unwrap();
    let Some(entry) = probe("test.root", "read") else {
        return;
    };
    let mut probe = start(entry, Some(first), Map::new());
    assert_eq!(probe.run("read-project"), "read: first");
    probe.instance.set_project_root(Some(second));
    probe.expect_started();
    assert_eq!(probe.run("read-project"), "read: second");
    assert!(probe.log_text().contains("probe: deactivated"));
}

/// The first instance compiles the component, the second runs the same code, and once both have
/// stopped the next one loads it from the cache (release 0.9.0: one compiled code per process).
#[test]
fn a_plugins_instances_share_its_code_and_the_cache_keeps_it() {
    let Some(entry) = unique_probe("test.cache", "none") else {
        return;
    };
    let first = start(entry.clone(), None, Map::new());
    let second = start(entry.clone(), None, Map::new());
    let first_log = first.log_text();
    let second_log = second.log_text();
    assert!(first_log.contains("Compiled in"), "{first_log}");
    assert!(
        second_log.contains("Runs the code its other instance loaded"),
        "{second_log}"
    );
    let code = |id: &str| {
        crate::memory::snapshot()
            .into_iter()
            .filter(|store| &*store.id == id)
            .map(|store| store.code)
            .collect::<Vec<_>>()
    };
    let counted = code("test.cache");
    assert_eq!(counted.len(), 2, "{counted:?}");
    assert!(
        counted[0] > 0 && counted[1] == 0,
        "counted once: {counted:?}"
    );
    assert!(first.instance.stop_and_wait(Duration::from_secs(5)));
    assert!(second.instance.stop_and_wait(Duration::from_secs(5)));
    let third = start(entry, None, Map::new());
    let third_log = third.log_text();
    assert!(third_log.contains("Loaded from the cache"), "{third_log}");
}

#[test]
fn a_plugin_without_code_starts_and_ignores_calls() {
    let dir = temp_dir("declarative");
    std::fs::write(
        dir.join("flux-plugin.toml"),
        "id = \"test.theme\"\nname = \"Theme\"\nversion = \"1.0.0\"\napi = \"0.3\"\n",
    )
    .unwrap();
    let entry = load_dir(&dir, PluginSource::Installed).unwrap();
    let mut probe = start(entry, None, Map::new());
    probe.instance.run_command("anything", palette());
    probe.instance.send_event(Event::SettingsChanged);
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        matches!(probe.messages.try_recv(), Err(TryRecvError::Empty)),
        "no messages expected"
    );
}

#[test]
fn a_stopped_instance_says_nothing_more() {
    let Some(entry) = probe("test.quiet", "none") else {
        return;
    };
    let mut probe = start(entry, None, Map::new());
    probe.instance.run_command("hello", palette());
    assert_eq!(probe.notification(), "hello");
    // The plugin's thread waits for the window's answer to an editor call: what is queued next runs
    // only once the instance is let go — otherwise a quick thread says "hello" before the drop.
    probe.instance.run_command("echo", palette());
    let pending = match probe.next() {
        MessageKind::Call(HostCall::Editor {
            call: EditorCall::Active,
            reply,
        }) => reply,
        other => panic!("expected an editor call, got {other:?}"),
    };
    let Probe {
        instance,
        mut messages,
        log,
    } = probe;
    instance.run_command("hello", palette());
    instance.run_command("panic", palette());
    drop(instance);
    drop(pending);
    // The queued calls run (the panic too), and `deactivate` doesn't: the plugin trapped.
    std::thread::sleep(Duration::from_millis(300));
    while let Ok(message) = messages.try_recv() {
        assert!(
            matches!(message.kind, MessageKind::Logged),
            "unexpected {:?}",
            message.kind
        );
    }
    assert!(!log.lines().is_empty());
}
