//! Which pattern wins when patterns of the highlighting query capture the same text.

use serde::Deserialize;

/// Which pattern wins when patterns of the highlighting query capture the same text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryPrecedence {
    /// The later one: queries written for tree-sitter-highlight 0.21 and later.
    #[default]
    LastPattern,
    /// The earlier one: older queries, with special cases before generic ones.
    FirstPattern,
}
