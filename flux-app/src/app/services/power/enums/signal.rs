use flux_plugin::claude_remote::SystemEvent;

/// What the system tells Flux (on the main thread's run loop): the event, and for the sleep the
/// notification to acknowledge.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(in crate::app::services::power) enum Signal {
    Event(SystemEvent),
    WillSleep(isize),
    ThermalChanged,
}
