/// An outbound network route for country detection. Two agents with equal [`RouteKey`] share one
/// check.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RouteKey {
    /// Direct connection without a proxy.
    Direct,
    /// Traffic routed through this normalized proxy URL.
    Proxy(String),
}
