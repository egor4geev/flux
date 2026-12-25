//! What the engine reports, read: the video's frame rate, what a failure means.

use windows::Win32::Media::MediaFoundation::{
    IMFMediaEngine, IMFMediaEngineEx, MF_MEDIA_ENGINE_ERR, MF_MEDIA_ENGINE_ERR_ABORTED,
    MF_MEDIA_ENGINE_ERR_DECODE, MF_MEDIA_ENGINE_ERR_ENCRYPTED, MF_MEDIA_ENGINE_ERR_NETWORK,
    MF_MEDIA_ENGINE_ERR_SRC_NOT_SUPPORTED, MF_MT_FRAME_RATE,
};
use windows::Win32::System::Variant::VT_UI8;
use windows::core::{HRESULT, Interface};

/// The video's frames a second, from its stream's media type.
pub(in crate::services::video::windows) fn frame_rate(engine: &IMFMediaEngine) -> Option<f64> {
    let engine: IMFMediaEngineEx = engine.cast().ok()?;
    // SAFETY: plain calls on a live engine; a `VT_UI8` value owns nothing.
    unsafe {
        let streams = engine.GetNumberOfStreams().ok()?;
        (0..streams).find_map(|stream| {
            let value = engine.GetStreamAttribute(stream, &MF_MT_FRAME_RATE).ok()?;
            let value = &value.Anonymous.Anonymous;
            if value.vt != VT_UI8 {
                return None;
            }
            // The numerator in the high 32 bits, the denominator in the low.
            let packed = value.Anonymous.uhVal;
            let (numerator, denominator) = ((packed >> 32) as f64, (packed as u32) as f64);
            (numerator >= 1.0 && denominator >= 1.0).then_some(numerator / denominator)
        })
    }
}

/// What a failure the engine reported means.
pub(in crate::services::video::windows) fn describe(code: usize, hresult: u32) -> String {
    let what = match MF_MEDIA_ENGINE_ERR(code as i32) {
        MF_MEDIA_ENGINE_ERR_SRC_NOT_SUPPORTED => "the system can't play this file",
        MF_MEDIA_ENGINE_ERR_DECODE => "the video can't be decoded",
        MF_MEDIA_ENGINE_ERR_NETWORK => "the file can't be read",
        MF_MEDIA_ENGINE_ERR_ENCRYPTED => "the video is encrypted",
        MF_MEDIA_ENGINE_ERR_ABORTED => "the video's loading stopped",
        _ => "the video can't be played",
    };
    // MF_E_TOPO_CODEC_NOT_FOUND, MF_E_INVALIDMEDIATYPE: no decoder for the video's format.
    if matches!(hresult, 0xC00D_5212 | 0xC00D_36B4) {
        return format!(
            "{what}: no decoder for its format here (HEVC needs the system's HEVC Video \
             Extensions)"
        );
    }
    format!("{what} ({})", HRESULT(hresult as i32).message())
}
