/// How the board stage is painted on a given frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceMode {
    /// Page has not reported `Event::Ready` yet: paint an opaque backing or the last snapshot.
    OpaqueBacking,
    /// Open placement, page ready, no occlusion, and the host enabled native cutout.
    Live,
    /// Occluded by a menu/popup/drag/stretch, thumbnail/hidden, or host disabled cutout.
    SnapshotFallback,
}
