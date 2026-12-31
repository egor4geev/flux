use crate::run::ui::toolbar::structs::debugged_here::DebuggedHere;

/// What debugging adds to the capsule of a configuration.
pub(crate) enum CapsuleDebug {
    /// There is no debugger for it.
    Absent,
    /// The bug beside ▶ begins it.
    Ready,
    /// It goes on: the capsule is about it.
    Going(DebuggedHere),
}
