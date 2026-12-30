use std::io::Write;
use std::sync::Arc;

use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_ENCODING, CONTENT_TYPE, WWW_AUTHENTICATE};
use axum::http::{Method, Request, StatusCode};
use chrono::Utc;
use flate2::write::GzEncoder;
use flate2::Compression;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

use crate::api::{
    FeaturesResponse, HealthResponse, IngestResponse, OverviewResponse, RetentionResponse,
};
use crate::model::rate_limit::RateLimiter;
use crate::services::storage::TelemetryStore;

use super::super::structs::app_state::AppState;
use super::router::build_router;

const TEST_TOKEN: &str = "super-secret-stats-token-42";

fn test_state(global_burst: u32, install_rpm: u32) -> AppState {
    AppState {
        store: Arc::new(TelemetryStore::open_in_memory().expect("in-memory store")),
        rate_limiter: Arc::new(RateLimiter::new(global_burst, global_burst, install_rpm)),
        stats_token: Arc::from(TEST_TOKEN),
    }
}

fn gzip_bytes(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).expect("write gzip");
    encoder.finish().expect("finish gzip")
}

fn post_events_request(
    body: Vec<u8>,
    encoding: Option<&str>,
    content_type: Option<&str>,
) -> Request<Body> {
    let mut builder = Request::builder().method(Method::POST).uri("/v1/events");
    if let Some(enc) = encoding {
        builder = builder.header(CONTENT_ENCODING, enc);
    }
    if let Some(ct) = content_type {
        builder = builder.header(CONTENT_TYPE, ct);
    }
    builder.body(Body::from(body)).expect("request")
}

async fn read_json<T: serde::de::DeserializeOwned>(resp: axum::response::Response) -> T {
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("valid json")
}

#[tokio::test]
async fn health_endpoint_returns_ok_without_auth() {
    let app = build_router(test_state(100, 100));
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("response");

    assert_eq!(resp.status(), StatusCode::OK);
    let body: HealthResponse = read_json(resp).await;
    assert_eq!(body.status, "ok");
    assert_eq!(body.db, "ok");
}

const ALL_EVENT_KINDS: [&str; 22] = [
    "time_editor",
    "time_chat",
    "time_git",
    "time_board",
    "time_flow",
    "time_terminal",
    "time_other",
    "agent_claude",
    "agent_gemini",
    "agent_chatgpt",
    "agent_other",
    "subagent",
    "board_show",
    "board_save",
    "flow_success",
    "flow_fail",
    "flow_taint",
    "flow_remote",
    "region_block",
    "plugin_official",
    "crash",
    "cli_error",
];

async fn authed_get<T: serde::de::DeserializeOwned>(app: &axum::Router, uri: &str) -> T {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(uri)
                .header(AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK, "uri: {uri}");
    read_json(resp).await
}

#[tokio::test]
async fn ingests_all_22_event_kinds_deduplicates_and_serves_stats() {
    let app = build_router(test_state(100, 100));
    let now = Utc::now().timestamp() - 60;
    let events: Vec<Value> = ALL_EVENT_KINDS
        .iter()
        .enumerate()
        .map(|(i, kind)| json!({ "at": now + i as i64, "kind": kind }))
        .collect();
    let payload = json!({
        "batch_id": Uuid::new_v4().to_string(),
        "install_id": Uuid::new_v4().to_string(),
        "app_version": "0.11.0-beta.4",
        "os": "macos",
        "arch": "aarch64",
        "events": events,
    });
    let gz = gzip_bytes(payload.to_string().as_bytes());

    let r1 = app
        .clone()
        .oneshot(post_events_request(
            gz.clone(),
            Some("gzip"),
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(r1.status(), StatusCode::ACCEPTED);
    let b1: IngestResponse = read_json(r1).await;
    assert_eq!((b1.status.as_str(), b1.accepted), ("accepted", 22));

    let r2 = app
        .clone()
        .oneshot(post_events_request(
            gz,
            Some("gzip"),
            Some("application/json; charset=utf-8"),
        ))
        .await
        .expect("resp");
    assert!(r2.status().is_success());
    let b2: IngestResponse = read_json(r2).await;
    assert_eq!((b2.status.as_str(), b2.accepted), ("duplicate", 0));

    let overview: OverviewResponse = authed_get(&app, "/v1/stats/overview?days=14").await;
    assert_eq!(overview.summary.dau, 1);
    assert_eq!(overview.summary.active_minutes, 7);
    assert_eq!(overview.time_buckets.editor, 1);
    assert_eq!(overview.time_buckets.other, 1);

    let features: FeaturesResponse = authed_get(&app, "/v1/stats/features?days=14").await;
    assert_eq!(features.totals.agents.claude, 1);
    assert_eq!(features.totals.boards.show, 1);
    assert_eq!(features.totals.flows.remote, 1);
    assert_eq!(features.totals.errors.region_block, 1);
    assert_eq!(features.totals.errors.crash, 1);
    assert_eq!(features.totals.errors.cli_error, 1);

    let retention: RetentionResponse = authed_get(&app, "/v1/stats/retention?weeks=4").await;
    assert_eq!((retention.weeks, retention.cohorts.len()), (4, 4));
}

#[tokio::test]
async fn rejects_bad_headers_corrupt_gzip_and_oversized_payloads() {
    let app = build_router(test_state(100, 100));
    let plain = b"{}".to_vec();

    let missing_gzip = app
        .clone()
        .oneshot(post_events_request(
            plain.clone(),
            None,
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(missing_gzip.status(), StatusCode::BAD_REQUEST);

    let wrong_ct = app
        .clone()
        .oneshot(post_events_request(
            gzip_bytes(&plain),
            Some("gzip"),
            Some("text/plain"),
        ))
        .await
        .expect("resp");
    assert_eq!(wrong_ct.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    let corrupt_gz = app
        .clone()
        .oneshot(post_events_request(
            b"not-gzip-bytes".to_vec(),
            Some("gzip"),
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(corrupt_gz.status(), StatusCode::BAD_REQUEST);

    let oversized_compressed = vec![0u8; 64 * 1024 + 1];
    let too_large = app
        .clone()
        .oneshot(post_events_request(
            oversized_compressed,
            Some("gzip"),
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(too_large.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Gzip bomb: compresses cleanly to < 2 KiB, expands to 300 KiB (> 256 KiB cap).
    let bomb = gzip_bytes(&vec![b' '; 300 * 1024]);
    assert!(bomb.len() < 64 * 1024);
    let bomb_resp = app
        .oneshot(post_events_request(
            bomb,
            Some("gzip"),
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(bomb_resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn rejects_unknown_fields_and_invalid_contract_values() {
    let app = build_router(test_state(100, 100));
    let now = Utc::now().timestamp() - 10;

    let bad_payloads = [
        // Unknown top-level field
        json!({
            "batch_id": Uuid::new_v4().to_string(),
            "install_id": Uuid::new_v4().to_string(),
            "app_version": "0.11.0-beta.4",
            "os": "macos",
            "arch": "aarch64",
            "extra": "forbidden",
            "events": [{"at": now, "kind": "board_show"}]
        }),
        // Unknown event field
        json!({
            "batch_id": Uuid::new_v4().to_string(),
            "install_id": Uuid::new_v4().to_string(),
            "app_version": "0.11.0-beta.4",
            "os": "macos",
            "arch": "aarch64",
            "events": [{"at": now, "kind": "board_show", "path": "/secret"}]
        }),
        // Invalid kind
        json!({
            "batch_id": Uuid::new_v4().to_string(),
            "install_id": Uuid::new_v4().to_string(),
            "app_version": "0.11.0-beta.4",
            "os": "macos",
            "arch": "aarch64",
            "events": [{"at": now, "kind": "custom_event"}]
        }),
        // Invalid version
        json!({
            "batch_id": Uuid::new_v4().to_string(),
            "install_id": Uuid::new_v4().to_string(),
            "app_version": "0.11.0-rc.1",
            "os": "macos",
            "arch": "aarch64",
            "events": [{"at": now, "kind": "board_show"}]
        }),
        // Invalid os
        json!({
            "batch_id": Uuid::new_v4().to_string(),
            "install_id": Uuid::new_v4().to_string(),
            "app_version": "0.11.0",
            "os": "freebsd",
            "arch": "x86_64",
            "events": [{"at": now, "kind": "board_show"}]
        }),
    ];

    for payload in bad_payloads {
        let gz = gzip_bytes(payload.to_string().as_bytes());
        let resp = app
            .clone()
            .oneshot(post_events_request(
                gz,
                Some("gzip"),
                Some("application/json"),
            ))
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "payload: {payload}");
    }
}

#[tokio::test]
async fn protects_all_stats_routes_with_bearer_auth_and_validates_query() {
    let app = build_router(test_state(100, 100));

    for uri in [
        "/v1/stats/overview",
        "/v1/stats/features",
        "/v1/stats/retention",
        "/v1/stats/unknown",
        "/v1/stats/system",
        "/v1/stats/installs",
        "/v1/stats/funnel",
    ] {
        let no_auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(no_auth.status(), StatusCode::UNAUTHORIZED, "uri: {uri}");
        assert!(no_auth.headers().contains_key(WWW_AUTHENTICATE));

        let wrong_auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header(AUTHORIZATION, "Bearer wrong-token")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(wrong_auth.status(), StatusCode::UNAUTHORIZED, "uri: {uri}");
    }

    let bad_days = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/stats/overview?days=0")
                .header(AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(bad_days.status(), StatusCode::BAD_REQUEST);

    let bad_weeks = app
        .oneshot(
            Request::builder()
                .uri("/v1/stats/retention?weeks=99")
                .header(AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(bad_weeks.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rate_limits_excessive_ingest_requests_with_429() {
    let app = build_router(test_state(1, 10));
    let now = Utc::now().timestamp() - 10;
    let payload = json!({
        "batch_id": Uuid::new_v4().to_string(),
        "install_id": Uuid::new_v4().to_string(),
        "app_version": "0.11.0-beta.4",
        "os": "linux",
        "arch": "x86_64",
        "events": [{"at": now, "kind": "board_show"}]
    });
    let gz = gzip_bytes(payload.to_string().as_bytes());

    let first = app
        .clone()
        .oneshot(post_events_request(
            gz.clone(),
            Some("gzip"),
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(first.status(), StatusCode::ACCEPTED);

    let second = app
        .oneshot(post_events_request(
            gz,
            Some("gzip"),
            Some("application/json"),
        ))
        .await
        .expect("resp");
    assert_eq!(second.status(), StatusCode::TOO_MANY_REQUESTS);
}

fn v2(id: &str, channel: &str) -> Value {
    let mut b: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/batch.json")).unwrap();
    b["batch_id"] = json!(Uuid::new_v4().to_string());
    b["install_id"] = json!(id);
    b["channel"] = json!(channel);
    let now = Utc::now().timestamp();
    for item in b["events"].as_array_mut().unwrap() {
        item["at"] = json!(now);
    }
    b
}

async fn send(app: &axum::Router, b: &Value, gzip: bool) -> StatusCode {
    let data = b.to_string().into_bytes();
    let req = post_events_request(
        if gzip { gzip_bytes(&data) } else { data },
        gzip.then_some("gzip"),
        Some("application/json"),
    );
    app.clone().oneshot(req).await.unwrap().status()
}

#[tokio::test]
async fn rejects_inconsistent_v2_fields() {
    let app = build_router(test_state(100, 100));
    for (path, value) in [
        ("/schema_version", json!(3)),
        ("/channel", json!("nightly")),
        ("/system_profile/os_major", json!("15.1")),
        ("/system_profile/os_major", json!("１２")),
        ("/system_profile/os_major", json!("12345")),
        ("/system_profile/arch", json!("x86_64")),
        ("/environment/official_plugins", json!(["flux.private"])),
        (
            "/environment/official_plugins",
            json!(["flux.rust", "flux.rust"]),
        ),
        ("/system_profile", json!({"path":"x"})),
        ("/events/0", json!({"kind":"cli_error","reason":"panic"})),
        ("/events/0", json!({"kind":"crash","reason":"spawn_failed"})),
        (
            "/events/0",
            json!({"kind":"session_start","provider":"codex"}),
        ),
        ("/events/0", json!({"kind":"time_chat","adapter":"node"})),
        (
            "/events/0",
            json!({"kind":"startup_ms_bucket","value":"1-5m"}),
        ),
        ("/install_id", json!("12345678-0000-4000-0000-000000000000")),
    ] {
        let mut b = v2(&Uuid::new_v4().to_string(), "stable");
        *b.pointer_mut(path).unwrap() = value;
        b["events"][0]["at"] = json!(Utc::now().timestamp());
        assert_eq!(
            send(&app, &b, false).await,
            StatusCode::BAD_REQUEST,
            "{path}"
        );
    }
}

fn check_shape(sample: &Value, body: &Value) {
    match sample {
        Value::Object(map) => {
            assert_eq!(body.as_object().unwrap().len(), map.len(), "{body}");
            for (key, value) in map {
                if key.ends_with("_rate") {
                    assert!(body.get(key).is_some_and(
                        |v| v.is_null() || v.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x))
                    ));
                } else {
                    check_shape(value, &body[key]);
                }
            }
        }
        Value::Array(items) => {
            let actual = body.as_array().unwrap();
            assert!(!actual.is_empty(), "{sample}");
            for item in actual {
                check_shape(&items[0], item)
            }
        }
        _ => assert_eq!(
            std::mem::discriminant(sample),
            std::mem::discriminant(body),
            "{sample} vs {body}"
        ),
    }
}

async fn check_slice(app: &axum::Router, channel: &str, hide: bool, n: u64) {
    let samples: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/responses.json")).unwrap();
    for (key, sample) in samples.as_object().unwrap() {
        let uri = format!(
            "/v1/stats/{key}?channel={channel}&exclude_internal={}",
            u8::from(hide)
        );
        let r: Value = authed_get(app, &uri).await;
        check_shape(sample, &r);
        assert_eq!(r["channel"], channel);
        assert_eq!(r["exclude_internal"], hide);
        if key != "retention" {
            assert_eq!(r["days"], 30)
        }
        match key.as_str() {
            "overview" => {
                for field in ["dau", "wau", "mau", "total_installs", "engaged_installs"] {
                    assert_eq!(r["summary"][field], n, "{uri} {field}")
                }
                assert_eq!(r["summary"]["active_minutes"], n * 8);
                assert_eq!(r["time_buckets"]["debug_run"], n);
                assert_eq!(r["session_durations"][0]["count"], n);
                assert_eq!(r["versions"][0]["active_installs"], n);
                assert_eq!(r["daily"][29]["new_installs"], n);
            }
            "features" => {
                assert_eq!(
                    r["totals"]["errors"]["cli_errors_by_provider_reason"][0]["count"],
                    n
                );
                assert_eq!(r["totals"]["run_test_dap"]["adapters"][0]["count"], n);
                assert_eq!(r["daily"][29]["agent_turns"], n * 4);
            }
            "system" => {
                assert_eq!(r["official_plugins"][0]["installs"], n);
                assert_eq!(r["installs_with_profile"], n);
                assert_eq!(r["cli_agents"]["agy"], n);
                assert_eq!(r["peak_ram_buckets"][0]["count"], n);
            }
            "funnel" => {
                assert_eq!(r["steps"][9]["count"], n);
                assert_eq!(r["updates_applied"], n);
            }
            "installs" => {
                assert_eq!(r["total_matching"], n);
                for item in r["installs"].as_array().unwrap() {
                    assert_eq!(item["short_id"].as_str().unwrap().len(), 13);
                    assert_eq!(item["engaged"], true);
                }
            }
            "retention" => assert_eq!(r["cohorts"][7]["installs"], n),
            _ => panic!(),
        }
    }
}

#[tokio::test]
async fn six_reports_match_v2_shapes_and_filter_after_pruning() {
    let state = test_state(100, 100);
    let store = state.store.clone();
    let app = build_router(state);
    for (i, c) in ["stable", "stable", "beta", "beta", "beta"]
        .iter()
        .enumerate()
    {
        let id = format!("0000000{i}-1111-4000-8000-000000000000");
        let b = v2(&id, c);
        assert_eq!(send(&app, &b, i % 2 == 0).await, StatusCode::ACCEPTED);
        assert_eq!(send(&app, &b, i % 2 != 0).await, StatusCode::OK);
        if i == 1 {
            store.add_exclusion(&id, "").unwrap()
        }
        if i == 2 {
            store.add_exclusion("FLX-0000-0002", "").unwrap()
        }
    }
    let report = store
        .prune_expired(1, Utc::now().timestamp() + 172800)
        .unwrap();
    assert_eq!(report.raw_events_deleted, 270);
    for (channel, external, total) in [("stable", 1, 2), ("beta", 2, 3), ("all", 3, 5)] {
        check_slice(&app, channel, true, external).await;
        check_slice(&app, channel, false, total).await;
    }
}

#[tokio::test]
async fn channel_switch_deduplicates_people_and_combines_engagement() {
    let app = build_router(test_state(100, 100));
    let id = Uuid::new_v4().to_string();
    for (c, n) in [("stable", 1), ("beta", 2)] {
        let mut b = v2(&id, c);
        b["events"].as_array_mut().unwrap().truncate(n);
        if c == "stable" {
            for k in ["channel", "schema_version", "environment", "system_profile"] {
                b.as_object_mut().unwrap().remove(k);
            }
        }
        assert_eq!(send(&app, &b, false).await, StatusCode::ACCEPTED);
    }
    for (suffix, n, engaged) in [("", 1, 0), ("?channel=beta", 2, 0), ("?channel=all", 3, 1)] {
        let r: Value = authed_get(&app, &format!("/v1/stats/overview{suffix}")).await;
        assert_eq!(r["summary"]["active_minutes"], n);
        assert_eq!(r["summary"]["total_installs"], 1);
        assert_eq!(r["summary"]["engaged_installs"], engaged);
        assert_eq!(r["summary"]["dau"], 1);
    }
}

#[tokio::test]
async fn invalid_filters_are_rejected() {
    let app = build_router(test_state(100, 100));
    for query in [
        "channel=other",
        "exclude_internal=yes",
        "limit=501",
        "limit=0",
        "days=366",
        "weeks=53",
    ] {
        let req = Request::builder()
            .uri(format!("/v1/stats/installs?{query}"))
            .header(AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            app.clone().oneshot(req).await.unwrap().status(),
            StatusCode::BAD_REQUEST
        );
    }
}

#[tokio::test]
async fn latest_profile_wins_and_replayed_milestones_count_once() {
    let app = build_router(test_state(100, 100));
    let id = Uuid::new_v4().to_string();
    let mut b = v2(&id, "stable");
    let now = Utc::now().timestamp();
    b["events"] = json!([
        {"kind":"first_project_opened","at":now},
        {"kind":"app_first_launch","at":now}
    ]);
    assert_eq!(send(&app, &b, false).await, StatusCode::ACCEPTED);
    let mut older = b.clone();
    b["batch_id"] = json!(Uuid::new_v4().to_string());
    b["environment"]["official_plugins"] = json!(["flux.sql"]);
    b["system_profile"]["os_major"] = json!("26");
    assert_eq!(send(&app, &b, false).await, StatusCode::ACCEPTED);
    older["batch_id"] = json!(Uuid::new_v4().to_string());
    for event in older["events"].as_array_mut().unwrap() {
        event["at"] = json!(Utc::now().timestamp() - 86400);
    }
    assert_eq!(send(&app, &older, false).await, StatusCode::ACCEPTED);
    let s: Value = authed_get(&app, "/v1/stats/system").await;
    assert_eq!(
        s["official_plugins"],
        json!([{"plugin_id":"flux.sql","installs":1}])
    );
    assert_eq!(s["os_majors"][0]["os_major"], "26");
    let f: Value = authed_get(&app, "/v1/stats/funnel").await;
    assert_eq!(f["steps"][3]["count"], 1);
    assert_eq!(f["engaged_installs"], 1);
}

async fn send_install_events(app: &axum::Router, kinds: &[&str]) {
    let mut b = v2(&Uuid::new_v4().to_string(), "stable");
    b["events"] = Value::Array(
        kinds
            .iter()
            .map(|kind| json!({"kind":kind,"at":Utc::now().timestamp()}))
            .collect(),
    );
    assert_eq!(send(app, &b, false).await, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn funnel_requires_launch_for_every_step() {
    let app = build_router(test_state(100, 100));
    send_install_events(&app, &["first_project_opened", "update_applied"]).await;
    send_install_events(&app, &["app_first_launch"]).await;
    let r: Value = authed_get(&app, "/v1/stats/funnel").await;
    assert_eq!(r["total_installs"], 1);
    assert_eq!(r["engaged_installs"], 0);
    assert_eq!(r["updates_applied"], 1);
    assert_eq!(r["steps"][3]["count"], 0);
}

#[tokio::test]
async fn project_conversion_includes_skips_and_bounds_independent_steps() {
    let app = build_router(test_state(100, 100));
    send_install_events(
        &app,
        &[
            "app_first_launch",
            "onboarding_completed",
            "first_project_opened",
            "first_agent_turn_completed",
            "first_board_shown",
        ],
    )
    .await;
    send_install_events(
        &app,
        &[
            "app_first_launch",
            "onboarding_skipped",
            "first_project_opened",
            "first_board_shown",
        ],
    )
    .await;
    send_install_events(&app, &["app_first_launch"]).await;
    let r: Value = authed_get(&app, "/v1/stats/funnel").await;
    assert_eq!(r["steps"][3]["pct_of_prev"], 66.7);
    for step in r["steps"].as_array().into_iter().flatten() {
        for key in ["pct_of_total", "pct_of_prev"] {
            assert!(step[key]
                .as_f64()
                .is_some_and(|p| (0.0..=100.0).contains(&p)));
        }
    }
}

#[tokio::test]
async fn concurrent_peak_survives_new_and_late_profiles() {
    let app = build_router(test_state(100, 100));
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().timestamp();
    for (offset, peak, expected) in [(-2, "3-4", "3-4"), (0, "1", "3-4"), (-1, "5+", "5+")] {
        let mut b = v2(&id, "stable");
        b["environment"]["concurrent_agents_max"] = json!(peak);
        b["environment"]["uses_proxy"] = json!(offset != 0);
        b["events"] = json!([{"at":now+offset,"kind":"session_start"}]);
        assert_eq!(send(&app, &b, false).await, StatusCode::ACCEPTED);
        let s: Value = authed_get(&app, "/v1/stats/system").await;
        assert_eq!(s["concurrent_agents_buckets"][0]["bucket"], expected);
        if offset != -2 {
            assert_eq!(s["uses_proxy"]["no"], 1);
        }
    }
}

#[tokio::test]
async fn unscanned_project_is_absent_from_buckets() {
    let app = build_router(test_state(100, 100));
    let mut b = v2(&Uuid::new_v4().to_string(), "stable");
    if let Value::Object(env) = &mut b["environment"] {
        env.remove("project_files_bucket");
    }
    assert_eq!(send(&app, &b, false).await, StatusCode::ACCEPTED);
    let s: Value = authed_get(&app, "/v1/stats/system").await;
    assert_eq!(s["project_files_buckets"], json!([]));
}
