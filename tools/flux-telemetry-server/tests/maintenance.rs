use flux_telemetry_server::services::storage::TelemetryStore;
use rusqlite::Connection;
use std::process::Command;

#[test]
fn cli_manages_exclusions_backup_and_ttl() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("data.db");
    let backup = temp.path().join("backup.db");
    let cli = |name: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_flux-telemetry-server"))
            .arg(name)
            .arg("--db")
            .arg(&db)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(
        cli("exclude", &["--add", "flx-1234-abcd", "--note", "test"])
            .status
            .success()
    );
    assert!(!cli("exclude", &["--add", "flx-1234-xyz!"]).status.success());
    assert_eq!(cli("exclude", &["--list"]).stdout, b"flx-1234-abcd\ttest\n");
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch("INSERT INTO received_batches VALUES('a',0);
 INSERT INTO raw_events VALUES(NULL,'a','b',0,'1970-01-01','time_chat','0.11.0','macos','aarch64','{}',0,'stable');").unwrap();
    assert!(cli("backup", &["--output", backup.to_str().unwrap()])
        .status
        .success());
    assert!(cli("exclude", &["--remove", "flx-1234-abcd"])
        .status
        .success());
    assert!(cli("exclude", &["--list"]).stdout.is_empty());
    assert!(cli("prune", &["--ttl-days", "1"]).status.success());
    let copy = Connection::open(backup).unwrap();
    for table in ["received_batches", "raw_events", "excluded_installs"] {
        let count = |c: &Connection| {
            c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| {
                r.get::<_, u64>(0)
            })
            .unwrap()
        };
        assert_eq!((count(&conn), count(&copy)), (0, 1));
    }
}

#[test]
fn environment_exclusions_use_both_id_formats() {
    // Run in a separate process to avoid mutating other tests' environment.
    if std::env::var_os("FLUX_TEST_EXCLUSION_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "environment_exclusions_use_both_id_formats"])
            .env("FLUX_TEST_EXCLUSION_CHILD", "1")
            .env(
                "FLUX_TELEMETRY_EXCLUDED_INSTALLS",
                " flx-1234-5678, ABCDEFFF-0000-4000-8000-000000000001 ",
            )
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let store = TelemetryStore::open_in_memory().unwrap();
    let now = chrono::Utc::now();
    for id in ["12345678", "abcdefff", "aaaabbbb", "ccccdddd"] {
        let batch = serde_json::from_value(serde_json::json!({
        "batch_id":uuid::Uuid::new_v4().to_string(),
        "install_id":format!("{id}-0000-4000-8000-000000000001"),
        "app_version":"0.11.0","os":"macos","arch":"aarch64",
        "events":[{"kind":"agent_other","at":now.timestamp()}]
        }))
        .unwrap();
        let b = flux_telemetry_server::model::validation::validate_batch(batch, now.timestamp())
            .unwrap();
        store.ingest_batch(&b, now.timestamp()).unwrap();
    }
    store.add_exclusion("flx-aaaa-bbbb", "").unwrap();
    let summary = store.overview(1, now.date_naive()).unwrap().summary;
    assert_eq!((summary.total_installs, summary.engaged_installs), (1, 1));
    let q = flux_telemetry_server::api::StatsQuery {
        exclude_internal: Some("false".into()),
        ..Default::default()
    };
    assert_eq!(
        store.stats("overview", q, now.date_naive()).unwrap()["summary"]["dau"],
        4
    );
}

#[test]
fn invalid_exclusion_warns_and_skips() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let output = Command::new(env!("CARGO_BIN_EXE_flux-telemetry-server"))
        .args(["exclude", "--db"])
        .arg(temp.path().join("test.db"))
        .arg("--list")
        .env(
            "FLUX_TELEMETRY_EXCLUDED_INSTALLS",
            "flx-1234-5678,typo,flx-1111-2222",
        )
        .output()?;
    assert!(output.status.success());
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(warning.contains("FLUX_TELEMETRY_EXCLUDED_INSTALLS") && !warning.contains("typo"));
    Ok(())
}
