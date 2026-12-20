//! The system's motion preference and the scenario speed override.

/// Scenarios (feature `scenario`): `FLUX_SLOW_MOTION=<factor>` stretches every animation, so a
/// shot taken half a second after its step catches the middle of a transition.
#[cfg(feature = "scenario")]
pub(in crate::base) fn slow_motion() -> f32 {
    static FACTOR: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *FACTOR.get_or_init(|| {
        std::env::var("FLUX_SLOW_MOTION")
            .ok()
            .and_then(|factor| factor.parse::<f32>().ok())
            .filter(|factor| factor.is_finite() && *factor > 0.)
            .unwrap_or(1.)
    })
}

#[cfg(not(feature = "scenario"))]
pub(in crate::base) fn slow_motion() -> f32 {
    1.
}

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
pub(in crate::base) fn system_reduce_motion() -> bool {
    use objc::runtime::{BOOL, NO, Object};
    use objc::{class, msg_send, sel, sel_impl};
    // SAFETY: AppKit's shared workspace and a BOOL property, on the main thread.
    unsafe {
        let workspace: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let reduce: BOOL = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        reduce != NO
    }
}

/// Windows' "Animation effects" (Settings → Accessibility → Visual effects) is off.
#[cfg(windows)]
pub(in crate::base) fn system_reduce_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animate: windows_sys::core::BOOL = 1;
    // SAFETY: the call writes one BOOL into `animate`, which outlives it.
    let read = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0)
    };
    read != 0 && animate == 0
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(in crate::base) fn system_reduce_motion() -> bool {
    false
}
