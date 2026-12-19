//! Small values AVFoundation's calls take: the time zero, a CoreVideo key as an `NSString`.

use objc2_core_foundation::CFString;
use objc2_core_media::CMTime;
use objc2_foundation::NSString;

pub(in crate::services::video::macos) fn zero() -> CMTime {
    // SAFETY: a constant.
    unsafe { CMTime::new(0, 1) }
}

/// A CoreVideo key as the `NSString` it is toll-free bridged to.
pub(in crate::services::video::macos) fn cf_key(key: &CFString) -> &NSString {
    // SAFETY: `CFString` and `NSString` are toll-free bridged.
    unsafe { &*(key as *const CFString).cast::<NSString>() }
}
