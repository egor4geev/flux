//! Built-in timer and 5-field cron schedule evaluation (`flux.timer`, ADR-045 Part 4).
//!
//! Zero external dependencies: evaluates standard 5-field cron expressions (`min hour dom month dow`)
//! and fixed intervals (`interval_mins` / `interval_secs`) in local time via [`Clock::local_datetime`].
//!
//! [`Clock::local_datetime`]: crate::Clock::local_datetime

/// The structs, one per file.
mod structs {
    pub(super) mod cron_expr;
}
/// The code: the methods of the cron expression (named as its file), the parsing of its fields and
/// the timer settings and next fire time.
mod implementations {
    pub(super) mod cron_expr;
    pub(super) mod cron_fields;
    pub(super) mod timer_schedule;
}

use implementations::cron_fields::parse_field;
pub use implementations::timer_schedule::{
    MAX_INTERVAL_SECS, MIN_INTERVAL_MINS, MIN_INTERVAL_SECS, TIMER_CRON_TRIGGER,
    TIMER_INTERVAL_TRIGGER, TIMER_PLUGIN_ID, interval_period_secs, next_timer_fire,
    validate_timer_settings,
};
pub use structs::cron_expr::CronExpr;
