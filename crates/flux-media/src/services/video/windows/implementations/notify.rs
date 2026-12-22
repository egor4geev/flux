use windows::Win32::Media::MediaFoundation::{IMFMediaEngineNotify_Impl, MF_MEDIA_ENGINE_EVENT};

use crate::services::video::windows::Notify_Impl;

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> windows::core::Result<()> {
        if let Some(shared) = self.shared.upgrade() {
            shared.event(MF_MEDIA_ENGINE_EVENT(event as i32), param1, param2);
        }
        Ok(())
    }
}
