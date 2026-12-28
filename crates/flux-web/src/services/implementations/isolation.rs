use crate::Document;

/// The top document is fixed. Untrusted HTML enters an opaque sandbox only via srcdoc.
/// Both documents apply restrictive policies before any untrusted markup can be parsed.
pub(crate) const HOST: &str = include_str!("../../../native/host.html");
const BOOTSTRAP: &str = include_str!("../../../native/bootstrap.js");
const POLICY: &str = "default-src 'none'; base-uri 'none'; connect-src 'none'; object-src 'none'; form-action 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; manifest-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:";

// These names are virtual. The native handler resolves only the path and never contacts DNS.
#[cfg(windows)]
pub(super) const VIRTUAL: &str = "https://flux-preview.invalid";
#[cfg(not(windows))]
pub(super) const VIRTUAL: &str = "flux-preview://localhost";

fn permissions(policy: &str) -> String {
    policy
        .replace("base-uri 'none'", &format!("base-uri {VIRTUAL}"))
        .replace("connect-src 'none'", &format!("connect-src {VIRTUAL}"))
        .replace(
            "script-src 'unsafe-inline'",
            &format!("script-src 'unsafe-inline' {VIRTUAL}"),
        )
        .replace(
            "style-src 'unsafe-inline'",
            &format!("style-src 'unsafe-inline' {VIRTUAL}"),
        )
        .replace("img-src data:", &format!("img-src {VIRTUAL} data:"))
        .replace("font-src data:", &format!("font-src {VIRTUAL} data:"))
        .replace("media-src data:", &format!("media-src {VIRTUAL} data:"))
}

pub(super) fn host(preview: bool) -> String {
    if preview {
        permissions(HOST)
    } else {
        HOST.to_owned()
    }
}

pub(super) fn resource_path(url: &str) -> Option<&str> {
    let path = url.strip_prefix(VIRTUAL)?;
    (path.len() <= 4096 && path.starts_with('/') && !path.starts_with("//")).then_some(path)
}

pub(crate) fn load(doc: &Document) -> String {
    let inspect = if doc.preview().is_some() {
        include_str!("../../../native/diagnostics.js")
    } else {
        include_str!("../../../native/board_fetch.js")
    };
    let picker = include_str!("../../../native/inspect.js");
    let (policy, base) = match doc.preview() {
        None => (POLICY.to_owned(), String::new()),
        Some(target) => {
            let path = target
                .path()
                .replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            (
                permissions(POLICY),
                format!(r#"<base href="{VIRTUAL}{path}">"#),
            )
        }
    };
    let source = format!(
        r#"<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="{policy}"><meta name="referrer" content="no-referrer"><meta http-equiv="x-dns-prefetch-control" content="off">{base}<script>{BOOTSTRAP}</script><script>{inspect}</script><script>{picker}</script>{}"#,
        doc.html()
    );
    serde_json::json!({"flux":"load","html":source}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_preview_can_load_virtual_resources() {
        let mut doc = Document::new("<div>Hi</div>".into(), serde_json::Value::Null).unwrap();
        assert_eq!(host(false), HOST);
        assert!(!load(&doc).contains(VIRTUAL));
        assert!(load(&doc).contains("window.fetch = async"));
        assert!(load(&doc).contains("connect-src 'none'"));
        doc.preview = Some(crate::PreviewTarget::parse("localhost:8080/a?q=b&x=3").unwrap());
        assert!(host(true).contains(VIRTUAL));
        assert!(load(&doc).contains(&format!("{VIRTUAL}/a?q=b&amp;x=3")));
        assert!(resource_path(&format!("{VIRTUAL}.other/a")).is_none());
        assert_eq!(resource_path(&format!("{VIRTUAL}/a.js")), Some("/a.js"));
    }

    #[test]
    fn only_a_fixed_top_frame_has_a_bridge() {
        let attack = "</script></iframe><script>window.parent.postMessage('answer','*')</script>";
        let doc = Document::new(attack.into(), serde_json::Value::Null).unwrap();
        let data: serde_json::Value = serde_json::from_str(&load(&doc)).unwrap();
        let source = data["html"].as_str().unwrap();
        assert!(source.ends_with(attack));
        assert!(source.find(POLICY) < source.find(BOOTSTRAP));
        assert!(HOST.contains("sandbox=\"allow-scripts\""));
        assert!(!HOST.contains(attack));
        for rule in [
            "default-src 'none'",
            "connect-src 'none'",
            "base-uri 'none'",
            "frame-src 'none'",
            "form-action 'none'",
            "worker-src 'none'",
        ] {
            assert!(POLICY.contains(rule));
        }
    }
}
