//! Country codes: the services' answers, user-typed code lists, flags.

use serde_json::Value;

use crate::services::region::Location;

/// Parses Cloudflare's `cdn-cgi/trace` response (`ip=...`, `loc=FI`).
pub fn parse_trace(text: &str) -> Option<Location> {
    let mut country = None;
    let mut ip = None;
    for line in text.lines() {
        match line.split_once('=') {
            Some(("loc", value)) => country = normalize(value),
            Some(("ip", value)) if !value.trim().is_empty() => ip = Some(value.trim().to_string()),
            _ => {}
        }
    }
    Some(Location {
        country: country?,
        ip,
    })
}

/// Parses `api.country.is` JSON (`{"ip":"...","country":"FI"}`).
pub fn parse_country_is(text: &str) -> Option<Location> {
    let value: Value = serde_json::from_str(text).ok()?;
    Some(Location {
        country: normalize(value["country"].as_str()?)?,
        ip: value["ip"].as_str().map(str::to_string),
    })
}

/// Normalizes a two-letter ISO country code (`"fi"` -> `Some("FI")`), excluding `"XX"`.
pub fn normalize(code: &str) -> Option<String> {
    let code = code.trim().to_ascii_uppercase();
    let letters = code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_uppercase());
    (letters && code != "XX").then_some(code)
}

/// Parses a comma/semicolon/whitespace-separated country code list into unique normalized codes.
pub fn parse_codes(text: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for code in words(text).filter_map(normalize) {
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    codes
}

/// Returns tokens from `text` that are not valid ISO country codes.
pub fn invalid_codes(text: &str) -> Vec<String> {
    words(text)
        .filter(|word| normalize(word).is_none())
        .map(str::to_string)
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|word| !word.is_empty())
}

/// Converts a two-letter country code to its Unicode flag emoji (`"FI"` -> `"🇫🇮"`).
pub fn flag(code: &str) -> String {
    let Some(code) = normalize(code) else {
        return String::new();
    };
    code.bytes()
        .filter_map(|letter| char::from_u32(0x1F1E6 + u32::from(letter - b'A')))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_and_flags_parse() {
        let trace = "ip=203.0.113.7\nloc=FI\n";
        assert_eq!(
            parse_trace(trace),
            Some(Location {
                country: "FI".into(),
                ip: Some("203.0.113.7".into()),
            })
        );
        assert_eq!(flag("FI"), "🇫🇮");
        assert_eq!(parse_codes("ru, by; ru"), ["RU", "BY"]);
    }
}
