/// Options controlling dry-run simulation behavior.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DryRunOptions {
    /// When `true`, simulated `Approval` nodes follow the `"rejected"` branch instead of `"approved"`.
    pub simulate_approval_reject: bool,
}
