use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_av_foundation::{AVPlayer, AVPlayerItem, AVPlayerItemVideoOutput};
use objc2_foundation::NSObjectProtocol;

/// AVFoundation's objects: touched on the main thread only (`Player::main`), except the output.
pub(in crate::services::video::macos) struct Av {
    pub(in crate::services::video::macos) player: Retained<AVPlayer>,
    pub(in crate::services::video::macos) item: Retained<AVPlayerItem>,
    pub(in crate::services::video::macos) output: Retained<AVPlayerItemVideoOutput>,
    pub(in crate::services::video::macos) observers:
        Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}
