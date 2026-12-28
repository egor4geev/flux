use crate::{AccessDecision, BoardAccess};
use std::sync::atomic::{AtomicU64, Ordering};
use url::{Host, Url};

static NEXT_PROMPT: AtomicU64 = AtomicU64::new(1);

impl BoardAccess {
    /// Stage a single GET request. The caller must display the entire returned address.
    /// No DNS resolution or other network activity takes place here.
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
    /// The caller can skip the prompt only for the identical URL in this document.
    pub fn permits(&self, address: &str) -> bool {
        self.allowed.contains(address)
    }

    /// Return the original destination once. Never accept another URL with the answer.
    pub fn authorize(&mut self, token: u64, choice: AccessDecision) -> Option<crate::ApprovedGet> {
        self.decide(token, choice).map(crate::ApprovedGet)
    }
    fn decide(&mut self, token: u64, choice: AccessDecision) -> Option<String> {
        if self.pending.as_ref()?.0 != token {
            return None;
        }
        let (_, address) = self.pending.take()?;
        match choice {
            AccessDecision::Deny => return None,
            AccessDecision::Once => (),
            AccessDecision::ForBoard => {
                self.allowed.insert(address.clone());
            }
        }
        Some(address)
    }

    pub fn addresses(&self) -> impl Iterator<Item = &str> {
        self.allowed.iter().map(String::as_str)
    }

    pub fn revoke(&mut self, address: &str) {
        self.allowed.remove(address);
        if self.pending.as_ref().is_some_and(|(_, url)| url == address) {
            self.pending = None;
        }
    }
}

// This only validates display and identity. The transport must independently enforce public
// destinations at connection time, reject redirects and never attach browser credentials.
fn valid_address(s: &str) -> bool {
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
    const URL: &str = "https://example.org/data?a=1";

    #[test]
    fn only_a_current_native_answer_can_grant_access() {
        let mut a = BoardAccess::default();
        let mut b = BoardAccess::default();
        let id = a.request(URL).unwrap().0;
        assert!(!a.permits(URL));
        assert!(a.request(URL).is_none());
        let other = b.request(URL).unwrap().0;
        assert!(a.decide(other, AccessDecision::ForBoard).is_none());
        assert_eq!(a.decide(id, AccessDecision::Once).as_deref(), Some(URL));
        assert!(!a.permits(URL));
        assert!(a.decide(id, AccessDecision::ForBoard).is_none());
        assert!(b.decide(other, AccessDecision::Deny).is_none());
        assert!(!b.permits(URL));
    }

    #[test]
    fn grants_are_exact_revocable_and_local_to_the_instance() {
        let mut a = BoardAccess::default();
        let id = a.request(URL).unwrap().0;
        a.decide(id, AccessDecision::ForBoard).unwrap();
        assert!(a.permits(URL));
        assert!(!a.permits("https://example.org/data?a=2"));
        assert!(!BoardAccess::default().permits(URL));
        let id = a.request(URL).unwrap().0;
        a.revoke(URL);
        assert!(a.decide(id, AccessDecision::ForBoard).is_none());
        assert_eq!(a.addresses().count(), 0);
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
