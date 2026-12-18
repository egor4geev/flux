//! The computer for remote work with Claude (API 0.6, the bot's part 1): a plugin keeps it awake
//! while the user is away ([`set_awake`]), and hears when the screen locks or unlocks, the computer
//! goes to sleep or wakes, the power adapter comes or goes ([`RemoteEvent::System`]).
//!
//! Flux keeps the computer awake while any plugin asks — always, or only while on the adapter;
//! closing a laptop's lid still puts it to sleep. Nothing polls: the system tells Flux.
//!
//! - macOS: an IOKit power assertion (`PreventUserIdleSystemSleep`); the power sources' change
//!   notification; the screen lock's distributed notifications (`com.apple.screenIsLocked` /
//!   `…Unlocked`); the system power notifications of IOKit — going to sleep is acknowledged about
//!   two seconds late ([`SLEEP_HOLD`]), so a plugin's last request goes out.
//! - Windows: the thread execution state of the app's main thread (`SetThreadExecutionState`); the
//!   power source read when asked (`GetSystemPowerStatus`); the events come as the messages of a
//!   hidden top-level window of Flux's own, on a thread of its own with its message loop — a
//!   message-only window gets no broadcasts: the session's lock and unlock
//!   (`WTSRegisterSessionNotification` → `WM_WTSSESSION_CHANGE`), going to sleep and waking
//!   (`WM_POWERBROADCAST`: `PBT_APMSUSPEND`; `PBT_APMRESUMEAUTOMATIC` and `PBT_APMRESUMESUSPEND`,
//!   one wake for both; `RegisterSuspendResumeNotification` for the systems that sleep in modern
//!   standby), the adapter (`RegisterPowerSettingNotification` of `GUID_ACDC_POWER_SOURCE`). The
//!   lock at start is the session's (`WTSQuerySessionInformationW`; unlocked when it can't be
//!   told). Windows doesn't wait for apps before sleeping: the event goes, nothing is held.

/// The enums, one per file.
mod enums {
    pub(super) mod signal;
}
/// The structs, one per file.
mod structs {
    pub(super) mod power_state;
}
/// The code: holding the computer awake as the plugins ask, the system's events, each
/// system's calls.
mod implementations {
    pub(super) mod keeping_awake;
}

use enums::signal::Signal;
#[cfg(doc)]
use flux_plugin::claude_remote::RemoteEvent;
#[cfg(doc)]
use implementations::keeping_awake::SLEEP_HOLD;
pub(crate) use implementations::keeping_awake::init;
pub(crate) use implementations::keeping_awake::set_awake;
pub(crate) use implementations::keeping_awake::state;
pub(crate) use implementations::keeping_awake::thermal_level;
use structs::power_state::Power;
