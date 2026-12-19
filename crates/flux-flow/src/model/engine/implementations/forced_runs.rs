//! How a forced run (run now) sees a node's guard and limits router.

use crate::model::{GuardConfig, QuotaRouterConfig};

/// A guard as a forced run sees it: its targets and condition still decide, its timing — quiet
/// hours, cooldown, streak — doesn't.
pub(in crate::model::engine) fn forced_guard(cfg: &GuardConfig) -> GuardConfig {
    GuardConfig {
        cooldown_secs: 0,
        max_streak: 0,
        quiet_hours: None,
        ..cfg.clone()
    }
}

/// A limits router as a forced run sees it: no quota reserve, so an agent with any quota left is
/// chosen; an exhausted one or one blocked by the country check still isn't.
pub(in crate::model::engine) fn forced_router(cfg: &QuotaRouterConfig) -> QuotaRouterConfig {
    let mut cfg = cfg.clone();
    for candidate in &mut cfg.agents {
        candidate.reserve_5h_pct = 0;
        candidate.reserve_7d_pct = None;
    }
    cfg
}
