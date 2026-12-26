use crate::Document;

/// The top document is fixed. Untrusted HTML enters an opaque sandbox only via srcdoc.
/// Both documents apply restrictive policies before any untrusted markup can be parsed.
pub(crate) const HOST: &str = include_str!("../../../native/host.html");
const BOOTSTRAP: &str = include_str!("../../../native/bootstrap.js");
const POLICY: &str = "default-src 'none'; base-uri 'none'; connect-src 'none'; object-src 'none'; form-action 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; manifest-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:";

pub(crate) fn load(doc: &Document) -> String {
    let source = format!(
        r#"<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="{POLICY}"><meta name="referrer" content="no-referrer"><meta http-equiv="x-dns-prefetch-control" content="off"><script>{BOOTSTRAP}</script>{}"#,
        doc.html()
    );
    serde_json::json!({"flux":"load","html":source}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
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
