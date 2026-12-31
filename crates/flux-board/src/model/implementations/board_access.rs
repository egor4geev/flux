use crate::BoardAccess;
use url::{Host, Url};

impl BoardAccess {
    /// `sites` belong to the board, `shared` to every board (`None`: there is no common list).
    pub fn new(sites: Vec<String>, shared: Option<Vec<String>>) -> Self {
        Self { sites, shared }
    }

    /// Whether an address may be loaded without a question: its site is in a list, name for name.
    pub fn permits(&self, address: &str) -> bool {
        site_of(address).is_some_and(|site| self.sites.contains(&site) || self.is_shared(&site))
    }

    /// The board's own sites, without those every board may open.
    pub fn own_sites(&self) -> Vec<String> {
        let own = self.sites.iter().filter(|site| !self.is_shared(site));
        own.cloned().collect()
    }

    pub fn shared_sites(&self) -> Option<&[String]> {
        self.shared.as_deref()
    }

    fn is_shared(&self, site: &str) -> bool {
        let mut shared = self.shared.iter().flatten();
        shared.any(|known| known == site)
    }

    /// Only the user's answer to a question gets here (`RequestQueue::answer`).
    pub(in crate::model) fn allow(&mut self, site: &str) -> bool {
        let list = self.shared.as_mut().unwrap_or(&mut self.sites);
        let new = !list.iter().any(|known| known == site);
        if new {
            list.push(site.to_owned());
        }
        new
    }

    pub fn revoke(&mut self, site: &str) -> bool {
        let mut found = false;
        for list in std::iter::once(&mut self.sites).chain(&mut self.shared) {
            let before = list.len();
            list.retain(|known| known != site);
            found |= list.len() != before;
        }
        found
    }

    /// The common list as it is now. A site that has left it was revoked for every board, so this
    /// board loses it too. Turning the list off or on revokes nothing.
    pub fn set_shared(&mut self, shared: Option<Vec<String>>) -> bool {
        if self.shared == shared {
            return false;
        }
        if let (Some(before), Some(now)) = (&self.shared, &shared) {
            self.sites
                .retain(|site| !before.contains(site) || now.contains(site));
        }
        self.shared = shared;
        true
    }
}

/// Builds `(host, safe_label, has_hidden_parts)` for UI display without leaking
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
/// The site name of an address a board may ask for, `None` for any other address.
pub(in crate::model) fn site_of(address: &str) -> Option<String> {
    if address.len() > 1024 || !address.is_ascii() || address.contains(['\\', '@', '#']) {
        return None;
    }
    let url = Url::parse(address).ok()?;
    let Some(Host::Domain(host)) = url.host() else {
        return None;
    };
    let valid = host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    }) && url.as_str() == address
        && url.scheme() == "https"
        && url.port().is_none()
        && host.contains('.')
        && !host.ends_with('.')
        && !host.ends_with(".localhost")
        && !host.ends_with(".local")
        && !host.ends_with(".internal")
        && !host.ends_with(".onion");
    valid.then(|| host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    const URL: &str = "https://api.freecurrencyapi.com/v1/latest?apikey=demo_dummy_key&base_currency=USD&currencies=EUR,RUB";

    #[test]
    fn a_site_covers_its_own_addresses_and_nothing_similar() {
        let access = BoardAccess::new(vec!["api.example.com".into()], None);
        for address in [
            "https://api.example.com/",
            "https://api.example.com/v1/latest?base=USD",
            "https://api.example.com/v2/other/path?key=other&page=7",
        ] {
            assert!(access.permits(address), "{address}");
        }
        for address in [
            "https://example.com/",
            "https://example.org/",
            "https://v1.api.example.com/",
            "https://api.example.com.evil.com/",
            "https://evil-api.example.com/",
            "https://api-example.com/",
            "https://evil.com/api.example.com/",
            "https://evil.com/?https://api.example.com/",
            "https://api.example.com:8443/",
            "https://api.example.com:443/",
            "https://user@api.example.com/",
            "https://api.example.com@evil.com/",
            "https://evil.com\\@api.example.com/",
            "https://api.example.com/#part",
            "https://API.example.com/",
            "https://api.example.com./",
            "https://api.example.com",
            "http://api.example.com/",
            "api.example.com",
            "",
        ] {
            assert!(!access.permits(address), "{address}");
        }
    }

    #[test]
    fn a_site_is_listed_once_and_revoked_by_name() {
        let mut access = BoardAccess::default();
        assert!(access.allow("api.example.com"));
        assert!(!access.allow("api.example.com"));
        assert!(access.allow("cdn.example.com"));
        assert_eq!(access.own_sites(), ["api.example.com", "cdn.example.com"]);
        assert_eq!(access.shared_sites(), None);
        assert!(!access.revoke("example.com"));
        assert!(access.revoke("api.example.com"));
        assert!(!access.permits("https://api.example.com/"));
        assert!(access.permits("https://cdn.example.com/"));
    }

    fn sites(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_common_list_works_beside_the_boards_own() {
        let mut access = BoardAccess::new(
            sites(&["own.example.com", "both.example.com"]),
            Some(sites(&["both.example.com", "all.example.com"])),
        );
        for host in ["own", "both", "all"] {
            assert!(access.permits(&format!("https://{host}.example.com/")));
        }
        assert!(!access.permits("https://other.example.com/"));
        // Each site is shown once, where it opens most.
        assert_eq!(access.own_sites(), ["own.example.com"]);
        assert_eq!(
            access.shared_sites().unwrap(),
            ["both.example.com", "all.example.com"]
        );

        // «Always» is for every board now.
        assert!(access.allow("new.example.com"));
        assert!(!access.allow("new.example.com"));
        assert!(!access.allow("all.example.com"));
        assert_eq!(access.own_sites(), ["own.example.com"]);
        assert!(
            access
                .shared_sites()
                .unwrap()
                .contains(&"new.example.com".into())
        );

        // A revoked site doesn't stay behind in the other list.
        assert!(access.revoke("both.example.com"));
        assert!(!access.permits("https://both.example.com/"));
        assert!(access.revoke("own.example.com"));
        assert_eq!(access.own_sites(), [""; 0]);
    }

    #[test]
    fn the_common_list_changes_under_an_open_board() {
        let own = sites(&["own.example.com", "both.example.com"]);
        let mut access = BoardAccess::new(own.clone(), None);
        let permits = |access: &BoardAccess, host: &str| {
            access.permits(&format!("https://{host}.example.com/"))
        };
        assert!(!access.set_shared(None));

        // Turned on: the common sites open, the board's own stay.
        let both = sites(&["both.example.com", "all.example.com"]);
        assert!(access.set_shared(Some(both.clone())));
        assert!(!access.set_shared(Some(both.clone())));
        assert!(["own", "both", "all"].iter().all(|h| permits(&access, h)));

        // Allowed on another board.
        let mut more = both.clone();
        more.push("new.example.com".into());
        assert!(access.set_shared(Some(more)));
        assert!(permits(&access, "new"));

        // Turned off and on again: what is common waits, nothing of the board's own is lost.
        assert!(access.set_shared(None));
        assert!(!permits(&access, "all") && !permits(&access, "new"));
        assert_eq!(access.own_sites(), own);
        assert!(access.set_shared(Some(both)));

        // Revoked for every board: for this one too, though it had the site in its own list.
        assert!(access.set_shared(Some(sites(&["all.example.com"]))));
        assert!(!permits(&access, "both"));
        assert!(permits(&access, "own") && permits(&access, "all"));
        assert!(access.set_shared(None));
        assert_eq!(access.own_sites(), ["own.example.com"]);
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
        for address in [
            "file:///tmp/x",
            "http://example.org/",
            "https://localhost/",
            "https://app.localhost/",
            "https://printer.local/",
            "https://vault.internal/",
            "https://hidden.onion/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://user@example.org/",
            "https://example.org/#x",
            "https://example.org/../a",
            "https://example.org/\nx",
        ] {
            assert!(site_of(address).is_none(), "{address}");
        }
    }
}
