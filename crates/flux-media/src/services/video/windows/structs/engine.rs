use windows::Win32::Media::MediaFoundation::IMFMediaEngine;

/// The media engine, called from any thread.
#[derive(Clone)]
pub(in crate::services::video::windows) struct Engine(
    pub(in crate::services::video::windows) IMFMediaEngine,
);
