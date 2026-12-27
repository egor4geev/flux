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
    assert_eq!(overview.summary.total_active_minutes, 7);
    assert_eq!(overview.time_buckets_minutes.time_editor, 1);
    assert_eq!(overview.time_buckets_minutes.time_other, 1);

    let features: FeaturesResponse = authed_get(&app, "/v1/stats/features?days=14").await;
    assert_eq!(features.totals.agents.agent_claude, 1);
    assert_eq!(features.totals.boards.board_show, 1);
    assert_eq!(features.totals.flows.flow_remote, 1);
    assert_eq!(features.totals.other.region_block, 1);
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
    assert_eq!(missing_gzip.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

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
