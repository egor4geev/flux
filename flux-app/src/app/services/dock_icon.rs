//! Flux's picture in the Dock after an update that changed it (macOS).
//!
//! The Dock keeps the picture of an app that stays in it until the Dock itself starts again,
//! usually at the next login. The new Flux in the old one's place, its new date, registering it
//! with the system once more: after none of them does the Dock ask for the picture (0.10.0-beta.2
//! came with a new one, and the old one stayed). An app may hand the Dock its picture while it runs,
//! and Flux does — for as long as the Dock is older than the Flux in its place.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::App;
use objc::runtime::Object;
use objc::{class, msg_send, sel, sel_impl};

use crate::app::appkit::Size;
use crate::app::leftovers;

/// The system draws the picture on the main thread (12–50 ms): the first window comes first.
const AFTER_THE_WINDOW: Duration = Duration::from_millis(500);

/// The side of the picture, in points: the Dock gets one of the image's own size, twice that in pixels
/// on a Retina screen, and stretches it over the tile. The largest tile is 128 points. The system's
/// image is 32, which looked blurred (0.10.0-beta.2.1).
const SIDE: f64 = 256.;

/// Hands the Dock Flux's picture once the window is there, if the Dock may still show an older one.
pub(crate) fn init(cx: &mut App) {
    // Not a bundle (a build run from the terminal): nothing the Dock could remember.
    let Some(bundle) = flux_update::install::current_bundle() else {
        return;
    };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(AFTER_THE_WINDOW).await;
        cx.update(|_| {
            if is_outdated(dock_started(), put_in_place(&bundle)) {
                hand_over(&bundle);
                log::info!("the Dock runs since before this Flux was installed: gave it the icon");
            }
        })
        .ok();
    })
    .detach();
}

/// Whether the Dock may show the picture of an earlier Flux: it started before this one was put in
/// place. Unknown is no: the Dock's own picture follows the system's icon style, a given one doesn't.
fn is_outdated(dock_started: Option<SystemTime>, put_in_place: Option<SystemTime>) -> bool {
    dock_started
        .zip(put_in_place)
        .is_some_and(|(dock, flux)| dock < flux)
}

/// When the bundle was moved to where it is: a move changes the status of the folder, while its own
/// dates are those of the build.
fn put_in_place(bundle: &Path) -> Option<SystemTime> {
    use std::os::unix::fs::MetadataExt;

    let changed = u64::try_from(bundle.metadata().ok()?.ctime()).ok()?;
    Some(UNIX_EPOCH + Duration::from_secs(changed))
}

/// When the Dock of this user started.
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
fn dock_started() -> Option<SystemTime> {
    // SAFETY: AppKit's list of running apps, on the main thread; a nil array counts no apps.
    let pid: libc::pid_t = unsafe {
        let id: *mut Object =
            msg_send![class!(NSString), stringWithUTF8String: c"com.apple.dock".as_ptr()];
        let docks: *mut Object =
            msg_send![class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: id];
        let count: usize = msg_send![docks, count];
        if count == 0 {
            return None;
        }
        let dock: *mut Object = msg_send![docks, objectAtIndex: 0usize];
        msg_send![dock, processIdentifier]
    };
    leftovers::started(pid)
}

/// Shows the bundle's picture on Flux's tile in the Dock (and in the app switcher) until it quits.
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
fn hand_over(bundle: &Path) {
    let Ok(path) = std::ffi::CString::new(bundle.as_os_str().as_encoded_bytes()) else {
        return;
    };
    // SAFETY: AppKit's shared objects, on the main thread; the image is checked for nil, the copy (the
    // system may keep the image itself) is released once the application has retained it.
    unsafe {
        let path: *mut Object = msg_send![class!(NSString), stringWithUTF8String: path.as_ptr()];
        let workspace: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let icon: *mut Object = msg_send![workspace, iconForFile: path];
        if icon.is_null() {
            return;
        }
        let icon: *mut Object = msg_send![icon, copy];
        let size = Size {
            width: SIDE,
            height: SIDE,
        };
        let () = msg_send![icon, setSize: size];
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let () = msg_send![app, setApplicationIconImage: icon];
        let () = msg_send![icon, release];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dock_older_than_this_flux_is_given_the_picture() {
        let at = |seconds| Some(UNIX_EPOCH + Duration::from_secs(seconds));
        assert!(is_outdated(at(100), at(200)));
        // The Dock started again after the update: it has read the new picture itself.
        assert!(!is_outdated(at(200), at(100)));
        assert!(!is_outdated(at(100), at(100)));
        assert!(!is_outdated(None, at(100)));
        assert!(!is_outdated(at(100), None));
    }

    /// The archive keeps the build's dates, so the time of the update is that of the move.
    #[test]
    fn a_moved_bundle_was_put_in_place_when_it_was_moved() {
        let dir = std::env::temp_dir().join(format!("flux-dock-icon-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("new/Flux.app")).unwrap();
        let built = std::fs::File::open(dir.join("new/Flux.app")).unwrap();
        built
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000))
            .unwrap();
        // The status is kept in whole seconds here.
        let before = SystemTime::now() - Duration::from_secs(1);
        std::fs::rename(dir.join("new/Flux.app"), dir.join("Flux.app")).unwrap();
        let placed = put_in_place(&dir.join("Flux.app"));
        std::fs::remove_dir_all(&dir).ok();
        assert!(placed.unwrap() >= before);
        assert_eq!(put_in_place(&dir.join("Flux.app")), None);
    }
}
