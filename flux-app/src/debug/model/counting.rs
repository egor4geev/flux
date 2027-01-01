//! Which of the known debuggers a session had, for the statistics.

use flux_dap::{AdapterOrigin, DebugAdapter};

use crate::base::telemetry::DebugAdapterKind;

/// Only ours have names there: what a plugin or a project brings is their own business.
pub(crate) fn adapter_kind(adapter: &DebugAdapter) -> DebugAdapterKind {
    if adapter.origin != AdapterOrigin::Flux {
        return DebugAdapterKind::Custom;
    }
    match adapter.id.as_str() {
        "js-debug" => DebugAdapterKind::Node,
        "debugpy" => DebugAdapterKind::Python,
        "codelldb" => DebugAdapterKind::Codelldb,
        "delve" => DebugAdapterKind::Delve,
        _ => DebugAdapterKind::Custom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_flux_own_debuggers_are_named() {
        let ours = flux_dap::AdapterRegistry::default();
        let kinds: Vec<_> = ours.all().iter().map(adapter_kind).collect();
        for kind in [
            DebugAdapterKind::Node,
            DebugAdapterKind::Python,
            DebugAdapterKind::Codelldb,
            DebugAdapterKind::Delve,
        ] {
            assert_eq!(kinds.iter().filter(|there| **there == kind).count(), 1);
        }
        assert!(!kinds.contains(&DebugAdapterKind::Custom));

        let mut other = ours.get("debugpy").unwrap().clone();
        other.origin = AdapterOrigin::Project;
        assert_eq!(adapter_kind(&other), DebugAdapterKind::Custom);
    }
}
