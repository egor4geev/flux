//! Which capture wins when patterns overlap.

/// Which pattern wins when the same span is captured by several patterns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Precedence {
    /// The later pattern in the query. This is how tree-sitter-highlight has worked since 0.21, and
    /// most queries are written for it (the generic `(identifier) @variable` comes first, special
    /// cases after).
    #[default]
    LastPattern,
    /// The earlier pattern: queries left over from the days of the old tree-sitter-highlight
    /// (special cases come before generic ones).
    FirstPattern,
}
