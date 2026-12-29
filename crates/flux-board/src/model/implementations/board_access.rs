use super::sha256::{board_content_hash, random_hex_16, url_digest};
use crate::{AccessDecision, BoardAccess, NetworkGrant};
use std::sync::atomic::{AtomicU64, Ordering};
use url::{Host, Url};

static NEXT_PROMPT: AtomicU64 = AtomicU64::new(1);

impl BoardAccess {
    /// Binds one document instance to its board scope, HTML content hash, and persisted grants.
    pub fn for_document(scope_key: String, html: &str, grants: Vec<NetworkGrant>) -> Self {
        Self {
            scope_key,
            content_hash: board_content_hash(html),
            grants,
            pending: None,
        }
    }

    pub fn content_hash(&self) -> &str {
        &self.content_hash
    }

    /// Stage a single GET request. No DNS resolution or other network activity takes place here.
    pub fn request(&mut self, address: &str) -> Option<(u64, &str)> {
        if self.pending.is_some() || !valid_address(address) {
            return None;
        }
        let token = NEXT_PROMPT.fetch_add(1, Ordering::Relaxed);
        self.pending = Some((token, address.to_owned()));
        self.pending.as_ref().map(|(id, url)| (*id, url.as_str()))
    }

    pub fn pending(&self) -> Option<(u64, &str)> {
        self.pending.as_ref().map(|(id, url)| (*id, url.as_str()))
    }

    /// The caller can skip the prompt only for the exact URL bound to this scope and HTML content.
    pub fn permits(&self, address: &str) -> bool {
        if !valid_address(address) {
            return false;
        }
        self.grants.iter().any(|grant| {
            url_digest(&grant.salt, &self.scope_key, &self.content_hash, address)
                == grant.url_digest
        })
    }

    /// Return the original destination once, plus a newly created fingerprinted grant for `Always`.
    pub fn authorize(
        &mut self,
        token: u64,
        choice: AccessDecision,
    ) -> (Option<crate::ApprovedGet>, Option<NetworkGrant>) {
        let Some((address, grant)) = self.decide(token, choice) else {
            return (None, None);
        };
        (Some(crate::ApprovedGet(address)), grant)
    }

    fn decide(
        &mut self,
        token: u64,
        choice: AccessDecision,
    ) -> Option<(String, Option<NetworkGrant>)> {
        if self.pending.as_ref()?.0 != token {
            return None;
        }
        let (_, address) = self.pending.take()?;
        let new_grant = match choice {
            AccessDecision::Deny => return None,
            AccessDecision::Once => None,
            AccessDecision::Always => {
                if self.permits(&address) {
                    None
                } else {
                    let (host, safe_label, _) = redact_url_for_display(&address)?;
                    let salt = random_hex_16();
                    let digest = url_digest(&salt, &self.scope_key, &self.content_hash, &address);
                    let grant = NetworkGrant {
                        id: random_hex_16(),
                        host,
                        safe_label,
                        salt,
                        url_digest: digest,
                    };
                    self.grants.push(grant.clone());
                    Some(grant)
                }
            }
        };
        Some((address, new_grant))
    }

    pub fn grants(&self) -> &[NetworkGrant] {
        &self.grants
    }

    pub fn revoke_by_id(&mut self, grant_id: &str) -> bool {
        let Some(pos) = self.grants.iter().position(|g| g.id == grant_id) else {
            return false;
        };
        let removed = self.grants.remove(pos);
        if let Some((_, pending_url)) = &self.pending
            && url_digest(
                &removed.salt,
                &self.scope_key,
                &self.content_hash,
                pending_url,
            ) == removed.url_digest
        {
            self.pending = None;
        }
        true
    }
}

/// Builds `(host, safe_label, has_hidden_parts)` for UI display and persistence without leaking
/// query parameter values, bare query tokens, or opaque token-like path segments.
pub fn redact_url_for_display(s: &str) -> Option<(String, String, bool)> {
    let url = Url::parse(s).ok()?;
    let Host::Domain(host) = url.host()? else {
        return None;
    };
    let mut hidden = false;
    let safe_path = if url.path().is_empty() || url.path() == "/" {
        "/".to_owned()
    } else {
        let mut out = String::new();
        for segment in url.path().split('/').skip(1) {
            out.push('/');
            if looks_like_secret_segment(segment) {
                out.push('…');
                hidden = true;
            } else {
                out.push_str(segment);
            }
        }
        if out.is_empty() { "/".to_owned() } else { out }
    };
    let mut label = format!("https://{host}{safe_path}");
    if let Some(query) = url.query() {
        hidden = true;
        label.push('?');
        let mut first = true;
        for pair in query.split('&') {
            if !first {
                label.push('&');
            }
            first = false;
            if let Some((key, _)) = pair.split_once('=')
                && !key.is_empty()
                && key.len() <= 48
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                label.push_str(key);
                label.push_str("=…");
            } else {
                label.push('…');
            }
        }
    }
    Some((host.to_owned(), label, hidden))
}

fn looks_like_secret_segment(segment: &str) -> bool {
    if segment.contains(':') {
        return true;
    }
    segment.len() >= 28
        && !segment.contains('.')
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

// This only validates display and identity. The transport must independently enforce public
// destinations at connection time, reject redirects and never attach browser credentials.
pub(crate) fn valid_address(s: &str) -> bool {
    if s.len() > 1024 || !s.is_ascii() || s.contains(['\\', '@', '#']) {
        return false;
    }
    let Ok(url) = Url::parse(s) else { return false };
    let Some(Host::Domain(host)) = url.host() else {
        return false;
    };
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    }) && url.as_str() == s
        && url.scheme() == "https"
        && url.port().is_none()
        && host.contains('.')
        && !host.ends_with('.')
        && !host.ends_with(".localhost")
        && !host.ends_with(".local")
        && !host.ends_with(".internal")
        && !host.ends_with(".onion")
}

#[cfg(test)]
mod tests {
    use super::*;
    const URL: &str = "https://api.freecurrencyapi.com/v1/latest?apikey=demo_dummy_key&base_currency=USD&currencies=EUR,RUB";

    #[test]
    fn only_a_current_native_answer_can_grant_access() {
        let mut a = BoardAccess::for_document("scope-a".into(), "<p>a</p>", vec![]);
        let mut b = BoardAccess::for_document("scope-b".into(), "<p>b</p>", vec![]);
        let id = a.request(URL).unwrap().0;
        assert!(!a.permits(URL));
        assert!(a.request(URL).is_none());
        let other = b.request(URL).unwrap().0;
        assert!(a.decide(other, AccessDecision::Always).is_none());
        assert_eq!(a.decide(id, AccessDecision::Once).unwrap().0, URL);
        assert!(!a.permits(URL));
        assert!(a.decide(id, AccessDecision::Always).is_none());
        assert!(b.decide(other, AccessDecision::Deny).is_none());
        assert!(!b.permits(URL));
    }

    #[test]
    fn grants_are_exact_hashed_revocable_and_bound_to_scope_and_html() {
        let mut a = BoardAccess::for_document("scope-a".into(), "<p>v1</p>", vec![]);
        let id = a.request(URL).unwrap().0;
        let (approved, grant) = a.authorize(id, AccessDecision::Always);
        assert_eq!(approved.unwrap().0, URL);
        let grant = grant.expect("persisted grant created");
        assert_eq!(grant.host, "api.freecurrencyapi.com");
        assert_eq!(
            grant.safe_label,
            "https://api.freecurrencyapi.com/v1/latest?apikey=…&base_currency=…&currencies=…"
        );
        assert!(!grant.safe_label.contains("demo_dummy_key"));
        assert!(!grant.url_digest.contains("demo_dummy_key"));

        assert!(a.permits(URL));
        assert!(!a.permits(
            "https://api.freecurrencyapi.com/v1/latest?apikey=demo_dummy_key&base_currency=EUR"
        ));
        // Same grant cannot match a different scope or modified HTML.
        let other_scope =
            BoardAccess::for_document("scope-b".into(), "<p>v1</p>", vec![grant.clone()]);
        assert!(!other_scope.permits(URL));
        let changed_html =
            BoardAccess::for_document("scope-a".into(), "<p>v2</p>", vec![grant.clone()]);
        assert!(!changed_html.permits(URL));
        // Same scope + same HTML permits after reload.
        let reloaded =
            BoardAccess::for_document("scope-a".into(), "<p>v1</p>", vec![grant.clone()]);
        assert!(reloaded.permits(URL));

        assert!(a.revoke_by_id(&grant.id));
        assert!(!a.permits(URL));
        assert!(a.grants().is_empty());
    }

    #[test]
    fn redacts_query_values_and_secret_path_segments() {
        let (host, label, hidden) = redact_url_for_display(URL).unwrap();
        assert_eq!(host, "api.freecurrencyapi.com");
        assert_eq!(
            label,
            "https://api.freecurrencyapi.com/v1/latest?apikey=…&base_currency=…&currencies=…"
        );
        assert!(hidden);

        let (host, label, hidden) =
            redact_url_for_display("https://example.org/v1/rates.json").unwrap();
        assert_eq!(host, "example.org");
        assert_eq!(label, "https://example.org/v1/rates.json");
        assert!(!hidden);

        let (_, label, hidden) = redact_url_for_display(
            "https://api.example.com/bot12345:AAHsecretTokenValue/getMe?chat=1",
        )
        .unwrap();
        assert_eq!(label, "https://api.example.com/…/getMe?chat=…");
        assert!(hidden);
    }

    #[test]
    fn rejects_noncanonical_or_ambiguous_destinations() {
        let mut a = BoardAccess::default();
        for address in [
            "file:///tmp/x",
            "http://example.org/",
            "https://localhost/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://user@example.org/",
            "https://example.org/#x",
            "https://example.org/../a",
            "https://example.org/\nx",
        ] {
            assert!(a.request(address).is_none());
        }
    }
}
