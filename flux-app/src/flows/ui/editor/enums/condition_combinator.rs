use flux_flow::Condition;

/// Top-level combinator for the Guard condition editor.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flows::ui) enum ConditionCombinator {
    None,
    All,
    Any,
    /// Preserves complex externally authored nested conditions (e.g. `Condition::Not`) verbatim
    /// until the user explicitly switches modes.
    CustomPreserved(Condition),
}
