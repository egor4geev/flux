use super::super::{Peer, World};
use crate::StartKind;
use serde_json::Value;
use std::time::{Duration, Instant};

pub(in crate::services::session) fn observe(peer: &mut Peer, world: &mut World, output: &str) {
    if world.page.is_none() {
        return;
    }
    peer.url_text.push_str(output);
    let mut clean = String::new();
    let mut chars = peer.url_text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.next_if_eq(&'[').is_some() {
            for code in chars.by_ref() {
                if ('@'..='~').contains(&code) {
                    break;
                }
            }
        } else {
            clean.push(c)
        }
    }
    for (index, _) in clean.match_indices("http") {
        let candidate = &clean[index..];
        let token = candidate
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>'))
            .next()
            .unwrap_or_default();
        if let Some(url) = local(token) {
            if token.len() < candidate.len() {
                launch(world, &url)
            } else {
                world.candidate = Some((url, Instant::now() + Duration::from_millis(100)))
            }
            break;
        }
    }
    if peer.url_text.len() > 8192 {
        let cut = peer.url_text.ceil_char_boundary(peer.url_text.len() - 8192);
        peer.url_text.drain(..cut);
    }
}

// Only drop unmatched closing brackets. IPv6 literals and paths may contain pairs.
fn trim(text: &str) -> &str {
    let mut depth = [0usize; 3];
    let mut end = 0;
    for (offset, c) in text.char_indices() {
        match c {
            '(' => depth[0] += 1,
            '[' => depth[1] += 1,
            '{' => depth[2] += 1,
            ')' | ']' | '}' => {
                let i = match c {
                    ')' => 0,
                    ']' => 1,
                    _ => 2,
                };
                if depth[i] == 0 {
                    continue;
                }
                depth[i] -= 1
            }
            ',' | '.' | ';' | ':' | '!' | '"' | '\'' | '`' | '”' | '’' | '»' => continue,
            _ => {}
        }
        end = offset + c.len_utf8();
    }
    &text[..end]
}

fn local(token: &str) -> Option<String> {
    let (scheme, rest) = token.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let host = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]"]
        .into_iter()
        .find(|host| rest.starts_with(host))?;
    let tail = rest.strip_prefix(host)?.strip_prefix(':')?;
    let n = tail.bytes().take_while(u8::is_ascii_digit).count();
    let port = tail[..n].parse::<u16>().ok()?;
    let path = trim(&tail[n..]);
    if port == 0 || (!path.is_empty() && !path.starts_with(['/', '?', '#'])) {
        return None;
    }
    let host = if host == "0.0.0.0" { "localhost" } else { host };
    Some(format!("{scheme}://{host}:{port}{path}"))
}

pub(in crate::services::session) fn tick(world: &mut World) {
    if let Some((url, deadline)) = &world.candidate
        && *deadline <= Instant::now()
    {
        let url = url.clone();
        launch(world, &url)
    }
}
fn launch(world: &mut World, url: &str) {
    if let Some(mut page) = world.page.take() {
        world.candidate = None;
        substitute(&mut page, url);
        // Browser source mapping and setBreakpoints must use the same path spelling.
        if let Some(root) = page["webRoot"].as_str().map(std::path::Path::new)
            && root.is_absolute()
        {
            page["webRoot"] =
                Value::String(world.paths.outgoing(root).to_string_lossy().into_owned());
        }
        world
            .children
            .push((StartKind::Launch, page, Some(url.to_owned())))
    }
}
fn substitute(value: &mut Value, url: &str) {
    match value {
        Value::String(text) => *text = text.replace("{url}", url),
        Value::Array(items) => items.iter_mut().for_each(|item| substitute(item, url)),
        Value::Object(items) => items.values_mut().for_each(|item| substitute(item, url)),
        _ => {}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removes_only_unmatched_trailing_delimiters() {
        let url = "https://[::1]:8080/a(b)[c]{d})e(f)";
        for suffix in ["", ")]}", ",.;:!", "»", "’", "”", "'"] {
            assert_eq!(local(&format!("{url}{suffix}")).as_deref(), Some(url))
        }
    }

    #[test]
    fn allows_only_local_http_addresses() {
        for s in [
            "https://[::1]:8080/demo",
            "http://127.0.0.1:42",
            "http://localhost:3000/#a",
        ] {
            assert_eq!(local(s).as_deref(), Some(s))
        }
        for s in [
            "https://example.org:443/",
            "http://localhost:3000@remote/",
            "http://127.0.0.10:33",
            "http://localhost:70000/",
            "file://localhost:1/",
        ] {
            assert!(local(s).is_none())
        }
    }
}
