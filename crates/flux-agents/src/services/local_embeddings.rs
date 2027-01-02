//! Local-only llama.cpp embedding transport. No proxy, DNS or remote endpoint.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use crate::model::prompt_intelligence::{eligible, enhance, examples};

const PORT: u16 = 17987;
const LIMIT: usize = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(4);

pub(crate) fn auto_enabled() -> bool {
    std::env::var("FLUX_PROMPT_INTELLIGENCE").is_ok_and(|value| value == "auto")
}

pub(crate) fn enabled() -> bool {
    std::env::var("FLUX_PROMPT_INTELLIGENCE")
        .is_ok_and(|value| matches!(value.as_str(), "preview" | "auto"))
}

pub(crate) fn improve(prompt: &str) -> Option<String> {
    if !enabled() || !eligible(prompt) {
        return None;
    }
    let key = std::env::var("FLUX_PROMPT_INTELLIGENCE_KEY").ok()?;
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        return None;
    }
    let inputs = examples(prompt);
    let body = serde_json::to_vec(&serde_json::json!({
        "model": "flux-minilm",
        "input": &inputs,
    })).ok()?;
    let bytes = post(&body, &key)?;
    let vectors = parse_vectors(&bytes, inputs.len())?;
    enhance(prompt, &vectors)
}

fn post(body: &[u8], key: &str) -> Option<Vec<u8>> {
    let deadline = Instant::now() + TIMEOUT;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT).ok()?;
    stream.set_write_timeout(Some(TIMEOUT)).ok()?;
    write!(
        stream,
        "POST /v1/embeddings HTTP/1.0\r\nHost: 127.0.0.1:{PORT}\r\nAuthorization: Bearer {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ).ok()?;
    stream.write_all(body).ok()?;
    let mut response = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        stream.set_read_timeout(Some(deadline.checked_duration_since(Instant::now())?)).ok()?;
        let count = stream.read(&mut buffer).ok()?;
        if count == 0 {
            break;
        }
        if response.len() + count > LIMIT {
            return None;
        }
        response.extend_from_slice(&buffer[..count]);
    }
    let separator = response.windows(4).position(|v| v == b"\r\n\r\n")?;
    let headers = std::str::from_utf8(&response[..separator]).ok()?;
    if !matches!(headers.lines().next()?.split_whitespace().nth(1), Some("200")) {
        return None;
    }
    // llama-server sends a JSON body on HTTP/1.0 and closes the connection.
    // Reject unexpected transfer encodings instead of interpreting them as JSON.
    if headers.lines().any(|line| line.to_ascii_lowercase().starts_with("transfer-encoding:")) {
        return None;
    }
    Some(response[separator + 4..].to_vec())
}

fn parse_vectors(body: &[u8], count: usize) -> Option<Vec<Vec<f64>>> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let data = value.get("data")?.as_array()?;
    if data.len() != count {
        return None;
    }
    let mut vectors = vec![Vec::new(); count];
    for item in data {
        let index = usize::try_from(item.get("index")?.as_u64()?).ok()?;
        let target = vectors.get_mut(index)?;
        if !target.is_empty() {
            return None;
        }
        let embedding = item.get("embedding")?.as_array()?;
        if embedding.len() != 384 {
            return None;
        }
        *target = embedding.iter().map(serde_json::Value::as_f64).collect::<Option<_>>()?;
        if target.iter().any(|value| !value.is_finite()) {
            return None;
        }
    }
    Some(vectors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedding_indices_are_validated_and_ordered() {
        let item = |index, value| serde_json::json!({"index": index, "embedding": vec![value; 384]});
        let data = |items| serde_json::to_vec(&serde_json::json!({"data": items})).unwrap();
        let result = parse_vectors(&data(vec![item(1, 2.), item(0, 1.)]), 2).unwrap();
        assert_eq!(result[0][0], 1.);
        assert!(parse_vectors(&data(vec![item(0, 1.), item(0, 2.)]), 2).is_none());
        assert!(parse_vectors(&data(vec![item(2, 1.)]), 1).is_none());
        assert!(parse_vectors(b"not json", 1).is_none());
    }
}
