use super::super::Client;
use super::{storage, transport};
use crate::{
    membership::{MemberRole, MembershipError::*},
    model::membership::fixtures::{ADDRESS, HINT, claims, key, sign},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    thread,
    time::{Duration, Instant},
};

pub(super) fn offline(path: &Path) -> Client {
    Client {
        path: Some(path.to_owned()),
        server: None, // A call to the transport panics.
        test_key: Some(key()),
        #[cfg(feature = "scenario")]
        role: None,
        #[cfg(feature = "scenario")]
        api: None,
    }
}

fn accept(listener: &TcpListener) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                return socket;
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(5));
            }
            Err(err) => panic!("local accept failed: {err}"),
        }
    }
}

fn read_post(socket: &TcpStream) -> (String, Value) {
    let mut reader = BufReader::new(socket);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut length = None;
    for header in reader.by_ref().lines() {
        let header = header.unwrap().to_ascii_lowercase();
        if header.is_empty() {
            break;
        }
        if let Some(size) = header.strip_prefix("content-length:") {
            length = Some(size.trim().parse::<usize>().unwrap());
        }
    }
    let mut bytes = vec![0; length.unwrap()];
    reader.read_exact(&mut bytes).unwrap();
    (line, serde_json::from_slice(&bytes).unwrap())
}

fn server(replies: Vec<(u16, String)>) -> (String, thread::JoinHandle<Vec<(String, Value)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let thread = thread::spawn(move || {
        let mut posts = Vec::new();
        for (status, body) in replies {
            let mut socket = accept(&listener);
            posts.push(read_post(&socket));
            write!(socket, "HTTP/1.1 {status} Test\r\nConnection: close\r\nLocation: /redirect\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }
        posts
    });
    (url, thread)
}

fn response(payload: Value) -> String {
    let mut response = json!(sign(payload));
    response["ok"] = true.into();
    // Neither this conflicting unsigned object nor the server's key is trusted.
    response["payload"] = json!({"role":"nda", "member_number":0, "email_hint":ADDRESS});
    response["public_key_b64"] = "ignored".into();
    response.to_string()
}

#[test]
fn local_activation_persists_only_signed_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beta-badge.json");
    let sent = json!({"ok":true, "email_hint": HINT, "expires_in_sec":900}).to_string();
    let (url, handle) = server(vec![
        (200, sent.clone()),
        (200, sent),
        (200, response(claims())),
    ]);
    let mut client = offline(&path);
    client.server = Some(url);
    let address = format!("  {} ", ADDRESS.to_uppercase());
    let sent = client.request(&address, None).unwrap();
    assert!(sent.email_hint == HINT);
    assert_eq!(sent.expires_in, Duration::from_secs(900));
    client.request(&address, Some(" abc-1 ")).unwrap();
    assert!(!path.exists());
    let member = client.confirm(&address, "012-3 45\n").unwrap();
    assert_eq!(member.role, MemberRole::Pioneer);
    assert_eq!(member.member_number, Some(26));
    assert!(client.load() == Some(member));
    let raw = fs::read_to_string(&path).unwrap();
    assert!(!raw.contains(ADDRESS));
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(saved.as_object().unwrap().len(), 2);
    assert!(saved["payload_canonical"].is_string() && saved["signature_b64"].is_string());
    let posts = handle.join().unwrap();
    assert!(posts[0].0.starts_with("POST /api/beta/badge/request "));
    assert!(posts[0].1 == json!({"email": ADDRESS}));
    assert!(posts[1].1 == json!({"email": ADDRESS, "code":"ABC-1"}));
    assert!(posts[2].0.starts_with("POST /api/beta/badge/verify "));
    assert!(posts[2].1 == json!({"email": ADDRESS, "otp":"012345"}));
    client.remove().unwrap();
    assert!(client.load().is_none());
    assert!(!path.exists());
}

#[test]
fn an_unusual_hint_does_not_stop_before_the_code() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = offline(&dir.path().join("beta-badge.json"));
    let cases = [
        (ADDRESS, json!(HINT), HINT),
        (
            ADDRESS,
            json!("s•••e@example.invalid"),
            "s•••e@example.invalid",
        ),
        (ADDRESS, json!(ADDRESS), HINT),
        (ADDRESS, json!(ADDRESS.to_uppercase()), HINT),
        (ADDRESS, json!(format!("*{ADDRESS}")), HINT),
        (ADDRESS, json!(format!("to: {ADDRESS}")), HINT),
        (ADDRESS, json!("sample"), HINT),
        (ADDRESS, json!(""), HINT),
        (ADDRESS, json!(null), HINT),
        (
            "ab@example.invalid",
            json!("ab@example.invalid"),
            "a***@example.invalid",
        ),
        (
            "a@example.invalid",
            json!("a@example.invalid"),
            "a***@example.invalid",
        ),
    ];
    let replies = cases
        .iter()
        .map(|(_, hint, _)| json!({"ok":true, "email_hint":hint, "expires_in_sec":900}))
        .chain([
            json!({"ok":true, "expires_in_sec":900}),
            json!({"ok":false}),
        ])
        .map(|body| (200, body.to_string()))
        .collect();
    let (url, handle) = server(replies);
    client.server = Some(url);
    for (address, hint, expected) in cases {
        let sent = client.request(address, None);
        assert_eq!(
            sent.map(|s| s.email_hint).as_deref(),
            Ok(expected),
            "{hint}"
        );
    }
    let sent = client.request(ADDRESS, None);
    assert_eq!(sent.map(|s| s.email_hint).as_deref(), Ok(HINT));
    assert_eq!(client.request(ADDRESS, None), Err(BadAnswer));
    handle.join().unwrap();
}

#[test]
fn loading_is_offline_and_leaves_invalid_files_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beta-badge.json");
    let client = offline(&path);
    assert!(client.load().is_none());
    assert!(!path.exists());
    storage::save(&path, &sign(claims())).unwrap();
    assert_eq!(client.load().unwrap().role, MemberRole::Pioneer);
    let mut tampered = json!(sign(claims()));
    tampered["payload_canonical"] = "{}".into();
    let mut padded = json!(sign(claims())).to_string();
    padded.push_str(&" ".repeat(16384));
    for raw in [tampered.to_string(), "broken".into(), padded] {
        fs::write(&path, &raw).unwrap();
        assert!(client.load().is_none());
        assert!(fs::read_to_string(&path).unwrap() == raw);
    }
}

#[test]
fn invalid_input_never_reaches_transport() {
    let dir = tempfile::tempdir().unwrap();
    let client = offline(&dir.path().join("beta-badge.json"));
    assert_eq!(client.request("invalid", None), Err(InvalidEmail));
    assert_eq!(client.request(ADDRESS, Some("!")), Err(InvalidAccessCode));
    assert_eq!(client.confirm("invalid", "012345"), Err(InvalidEmail));
    assert_eq!(client.confirm(ADDRESS, "1"), Err(InvalidOtp));
}

#[test]
fn wrong_email_or_server_key_cannot_replace_the_stored_membership() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beta-badge.json");
    let mut client = offline(&path);
    storage::save(&path, &sign(claims())).unwrap();
    let previous = fs::read(&path).unwrap();
    let mut another = claims();
    another["email_sha256"] = "0".repeat(64).into();
    let mut with_server_key: Value = serde_json::from_str(&response(claims())).unwrap();
    with_server_key["public_key_b64"] = STANDARD.encode(key()).into();
    let (url, handle) = server(vec![
        (200, response(another)),
        (200, with_server_key.to_string()),
    ]);
    client.server = Some(url);
    for test_key in [Some(key()), None] {
        client.test_key = test_key;
        assert_eq!(client.confirm(ADDRESS, "012345"), Err(BadSignature));
        assert!(fs::read(&path).unwrap() == previous);
    }
    handle.join().unwrap();
}

#[cfg(unix)]
#[test]
fn private_file_replaces_symlink_without_reading_or_writing_its_target() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("original");
    let path = dir.path().join("beta-badge.json");
    storage::save(&target, &sign(claims())).unwrap();
    let previous = fs::read(&target).unwrap();
    symlink(&target, &path).unwrap();
    assert!(storage::read(&path).is_none());
    storage::save(&path, &sign(json!({}))).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    assert!(fs::read(target).unwrap() == previous);
    storage::remove(&path).unwrap();
    storage::remove(&path).unwrap();
}

#[test]
fn http_errors_ignore_body_and_redirects_and_distinguish_steps() {
    for (status, request, verify) in [
        (302, Server(302), Server(302)),
        (400, Server(400), WrongCode),
        (404, UnknownAddress, UnknownAddress),
        (429, TooManyRequests, TooManyRequests),
        (500, Server(500), Server(500)),
    ] {
        let (url, handle) = server(vec![(status, "not json".into()); 2]);
        for (step, expected) in [("request", request), ("verify", verify)] {
            assert_eq!(
                transport::post::<Value>(&url, step, json!({})),
                Err(expected)
            );
        }
        handle.join().unwrap();
    }
}

#[test]
fn response_size_and_json_limits_are_enforced() {
    let body = format!("{{}}{}", " ".repeat(65534));
    let (url, handle) = server(vec![
        (200, body.clone()),
        (200, body + " "),
        (200, "{".into()),
    ]);
    assert!(transport::post::<Value>(&url, "request", json!({})).is_ok());
    for _ in 0..2 {
        assert_eq!(
            transport::post::<Value>(&url, "request", json!({})),
            Err(BadAnswer)
        );
    }
    handle.join().unwrap();
}

#[cfg(feature = "scenario")]
#[test]
fn scenario_activates_and_unlinks_in_memory() {
    let mut client = offline(Path::new("unused"));
    client.path = None;
    client.api = Some("ok".into());
    assert!(client.load().is_none());
    client.request(ADDRESS, None).unwrap();
    let activated = client.confirm(ADDRESS, "000000").unwrap();
    assert_eq!(activated.role, MemberRole::Pioneer);
    assert_eq!(activated.pro_price_rub, Some(49));
    assert_eq!(activated.pro_discount_after_pct, Some(50));
    client.remove().unwrap();
    assert!(!Path::new("unused").exists());
}

#[test]
fn failed_disk_changes_are_reported_and_leave_no_temporary_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beta-badge.json");
    let mut client = offline(&path);
    fs::create_dir(&path).unwrap();
    let (url, handle) = server(vec![(200, response(claims()))]);
    client.server = Some(url);
    assert_eq!(client.confirm(ADDRESS, "012345"), Err(Storage));
    assert_eq!(client.remove(), Err(Storage));
    assert!(path.is_dir());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    handle.join().unwrap();
}
