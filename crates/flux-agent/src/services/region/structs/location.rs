/// Where the network sees this route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// ISO 3166-1 alpha-2, upper case: `"FI"`.
    pub country: String,
    /// Public IP address when reported by the service.
    pub ip: Option<String>,
}
