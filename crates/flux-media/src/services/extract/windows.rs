//! Windows offline extraction via Media Foundation (`IMFSourceReader`):
//! - `decode_audio_16k`: configures `MF_SOURCE_READER_FIRST_AUDIO_STREAM` as 16 kHz mono 16-bit
//!   PCM (`MFAudioFormat_PCM`).
//! - `extract_video_frames`: configures `MF_SOURCE_READER_FIRST_VIDEO_STREAM` with video
//!   processing enabled (`MFVideoFormat_RGB32`) and seeks to each sampled timestamp.
//!
//! Both `mfplat.dll` and `mfreadwrite.dll` are loaded dynamically at run time so Flux keeps
//! working cleanly on Windows N editions without Media Feature Pack.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use std::sync::OnceLock;

use image::RgbImage;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSourceReader,
    MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_AUDIO_STREAM,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION,
    MFAudioFormat_PCM, MFMediaType_Audio, MFMediaType_Video, MFSTARTUP_LITE, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{GUID, HRESULT, Interface, PCSTR, PCWSTR, s, w};

use super::{DecodedAudio, MAX_AUDIO_SAMPLES, RawFrame, TARGET_SAMPLE_RATE, sample_timestamps_ms};
use crate::MediaError;

type FnMfStartup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type FnMfCreateAttributes = unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;
type FnMfCreateMediaType = unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT;
type FnMfCreateSourceReaderFromUrl =
    unsafe extern "system" fn(PCWSTR, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT;

struct MfProcs {
    create_attributes: FnMfCreateAttributes,
    create_media_type: FnMfCreateMediaType,
    create_source_reader_from_url: FnMfCreateSourceReaderFromUrl,
}

static MF_PROCS: OnceLock<Result<MfProcs, String>> = OnceLock::new();

fn mf_procs() -> Result<&'static MfProcs, MediaError> {
    MF_PROCS
        .get_or_init(|| unsafe {
            let mfplat = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .map_err(|err| format!("mfplat.dll unavailable: {err}"))?;
            let mfreadwrite =
                LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                    .map_err(|err| format!("mfreadwrite.dll unavailable: {err}"))?;

            let startup: FnMfStartup = load_proc(mfplat, s!("MFStartup"))?;
            let create_attributes: FnMfCreateAttributes =
                load_proc(mfplat, s!("MFCreateAttributes"))?;
            let create_media_type: FnMfCreateMediaType =
                load_proc(mfplat, s!("MFCreateMediaType"))?;
            let create_source_reader_from_url: FnMfCreateSourceReaderFromUrl =
                load_proc(mfreadwrite, s!("MFCreateSourceReaderFromURL"))?;

            let hr = startup(MF_VERSION, MFSTARTUP_LITE);
            if hr.is_err() {
                return Err(format!("MFStartup failed: {hr:?}"));
            }
            Ok(MfProcs {
                create_attributes,
                create_media_type,
                create_source_reader_from_url,
            })
        })
        .as_ref()
        .map_err(|err| MediaError::Unsupported(err.clone()))
}

unsafe fn load_proc<T>(module: HMODULE, name: PCSTR) -> Result<T, String> {
    unsafe {
        let addr = GetProcAddress(module, name)
            .ok_or_else(|| "missing Media Foundation export".to_string())?;
        Ok(std::mem::transmute_copy(&addr))
    }
}

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn wide_path(path: &Path) -> Vec<u16> {
    // `std::fs::canonicalize` adds the Windows verbatim `\\?\` prefix, which
    // `MFCreateSourceReaderFromURL` rejects as an unsupported URL scheme.
    let raw = path.as_os_str();
    let stripped: std::borrow::Cow<'_, std::ffi::OsStr> = if let Some(s) = raw.to_str() {
        if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
            std::borrow::Cow::Owned(std::ffi::OsString::from(format!(r"\\{unc}")))
        } else if let Some(rest) = s.strip_prefix(r"\\?\") {
            std::borrow::Cow::Borrowed(std::ffi::OsStr::new(rest))
        } else {
            std::borrow::Cow::Borrowed(raw)
        }
    } else {
        std::borrow::Cow::Borrowed(raw)
    };
    stripped.encode_wide().chain(std::iter::once(0)).collect()
}

pub(super) fn decode_audio_16k(path: &Path) -> Result<DecodedAudio, MediaError> {
    let procs = mf_procs()?;
    let _com = ComGuard::init();
    let url = wide_path(path);

    unsafe {
        let mut reader_opt: Option<IMFSourceReader> = None;
        let hr = (procs.create_source_reader_from_url)(
            PCWSTR(url.as_ptr()),
            ptr::null_mut(),
            &mut reader_opt,
        );
        if hr.is_err() {
            return Err(MediaError::Format(format!(
                "MFCreateSourceReaderFromURL: {hr:?}"
            )));
        }
        let reader = reader_opt.ok_or_else(|| MediaError::Format("no source reader".into()))?;

        let stream = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        reader
            .SetStreamSelection(stream, true)
            .map_err(|err| MediaError::Format(format!("no audio stream: {err}")))?;

        let mut mt_opt: Option<IMFMediaType> = None;
        let hr = (procs.create_media_type)(&mut mt_opt);
        if hr.is_err() {
            return Err(MediaError::Format(format!("MFCreateMediaType: {hr:?}")));
        }
        let mt = mt_opt.ok_or_else(|| MediaError::Format("no media type".into()))?;
        mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, TARGET_SAMPLE_RATE)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, TARGET_SAMPLE_RATE * 2)
            .map_err(|err| MediaError::Format(err.to_string()))?;

        reader
            .SetCurrentMediaType(stream, None, &mt)
            .map_err(|err| MediaError::Format(format!("set PCM 16k output: {err}")))?;

        let mut pcm_i16 = Vec::new();
        while pcm_i16.len() < MAX_AUDIO_SAMPLES {
            let mut flags: u32 = 0;
            let mut sample_opt: Option<IMFSample> = None;
            reader
                .ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    None,
                    Some(&mut sample_opt),
                )
                .map_err(|err| MediaError::Format(format!("ReadSample audio: {err}")))?;
            if (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                break;
            }
            let Some(sample) = sample_opt else {
                continue;
            };
            let buf: IMFMediaBuffer = sample
                .ConvertToContiguousBuffer()
                .map_err(|err| MediaError::Format(err.to_string()))?;
            let mut ptr_data: *mut u8 = ptr::null_mut();
            let mut cur_len: u32 = 0;
            buf.Lock(&mut ptr_data, None, Some(&mut cur_len))
                .map_err(|err| MediaError::Format(err.to_string()))?;
            if !ptr_data.is_null() && cur_len >= 2 {
                let slice = std::slice::from_raw_parts(ptr_data, cur_len as usize);
                let remaining = MAX_AUDIO_SAMPLES - pcm_i16.len();
                for &chunk in slice.as_chunks::<2>().0.iter().take(remaining) {
                    pcm_i16.push(i16::from_le_bytes(chunk));
                }
            }
            let _ = buf.Unlock();
        }

        if pcm_i16.is_empty() {
            return Err(MediaError::Format(
                "audio stream contained no samples".into(),
            ));
        }
        let duration_ms = ((pcm_i16.len() as u64 * 1000) / u64::from(TARGET_SAMPLE_RATE)) as u32;
        Ok(DecodedAudio {
            pcm_i16,
            sample_rate: TARGET_SAMPLE_RATE,
            duration_ms,
        })
    }
}

pub(super) fn extract_video_frames(
    path: &Path,
    max_frames: u32,
    interval_secs: f32,
    _tile_size: u32,
) -> Result<(u32, Vec<RawFrame>), MediaError> {
    let procs = mf_procs()?;
    let _com = ComGuard::init();
    let url = wide_path(path);

    unsafe {
        let mut attrs_opt: Option<IMFAttributes> = None;
        let hr = (procs.create_attributes)(&mut attrs_opt, 1);
        if hr.is_err() {
            return Err(MediaError::Format(format!("MFCreateAttributes: {hr:?}")));
        }
        let attrs = attrs_opt.ok_or_else(|| MediaError::Format("no MF attributes".into()))?;
        attrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|err| MediaError::Format(err.to_string()))?;

        let mut reader_opt: Option<IMFSourceReader> = None;
        let hr = (procs.create_source_reader_from_url)(
            PCWSTR(url.as_ptr()),
            attrs.as_raw(),
            &mut reader_opt,
        );
        if hr.is_err() {
            return Err(MediaError::Format(format!(
                "MFCreateSourceReaderFromURL: {hr:?}"
            )));
        }
        let reader = reader_opt.ok_or_else(|| MediaError::Format("no source reader".into()))?;

        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader
            .SetStreamSelection(stream, true)
            .map_err(|err| MediaError::Format(format!("no video stream: {err}")))?;

        let mut mt_opt: Option<IMFMediaType> = None;
        let hr = (procs.create_media_type)(&mut mt_opt);
        if hr.is_err() {
            return Err(MediaError::Format(format!("MFCreateMediaType: {hr:?}")));
        }
        let mt = mt_opt.ok_or_else(|| MediaError::Format("no media type".into()))?;
        mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        reader
            .SetCurrentMediaType(stream, None, &mt)
            .map_err(|err| MediaError::Format(format!("set RGB32 output: {err}")))?;

        let cur_mt = reader
            .GetCurrentMediaType(stream)
            .map_err(|err| MediaError::Format(err.to_string()))?;
        let frame_size = cur_mt
            .GetUINT64(&MF_MT_FRAME_SIZE)
            .map_err(|err| MediaError::Format(format!("missing frame size: {err}")))?;
        let width = (frame_size >> 32) as u32;
        let height = (frame_size & 0xffff_ffff) as u32;
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err(MediaError::Format(format!(
                "invalid video frame size {width}x{height}"
            )));
        }
        let stride = cur_mt
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|raw| raw as i32)
            .unwrap_or((width * 4) as i32);

        // Duration in 100-nanosecond ticks.
        let duration_ms = reader
            .GetPresentationAttribute(0xFFFF_FFFF, &MF_PD_DURATION)
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .filter(|&ticks| ticks > 0)
            .map(|ticks| (ticks / 10_000) as u32)
            .unwrap_or(0);

        let targets = sample_timestamps_ms(duration_ms, interval_secs, max_frames);
        let mut frames = Vec::with_capacity(targets.len());

        for ts_ms in targets {
            let pos = PROPVARIANT::from(i64::from(ts_ms) * 10_000);
            let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pos);
            // Read up to a few samples after seeking until we get a non-empty frame.
            for _ in 0..8 {
                let mut flags: u32 = 0;
                let mut timestamp_100ns: i64 = 0;
                let mut sample_opt: Option<IMFSample> = None;
                let res = reader.ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut timestamp_100ns),
                    Some(&mut sample_opt),
                );
                if res.is_err() || (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    break;
                }
                let Some(sample) = sample_opt else {
                    continue;
                };
                if let Some(rgb) = sample_to_rgb(&sample, width, height, stride) {
                    let actual_ms = if timestamp_100ns >= 0 {
                        (timestamp_100ns / 10_000) as u32
                    } else {
                        ts_ms
                    };
                    frames.push(RawFrame {
                        timestamp_ms: actual_ms,
                        image: rgb,
                    });
                    break;
                }
            }
        }

        if frames.is_empty() {
            return Err(MediaError::Format(
                "could not decode any video frames".into(),
            ));
        }
        Ok((duration_ms, frames))
    }
}

unsafe fn sample_to_rgb(
    sample: &IMFSample,
    width: u32,
    height: u32,
    stride: i32,
) -> Option<RgbImage> {
    unsafe {
        let buf: IMFMediaBuffer = sample.ConvertToContiguousBuffer().ok()?;
        let mut ptr_data: *mut u8 = ptr::null_mut();
        let mut cur_len: u32 = 0;
        buf.Lock(&mut ptr_data, None, Some(&mut cur_len)).ok()?;
        let out = if !ptr_data.is_null() {
            let abs_stride = stride.unsigned_abs() as usize;
            let row_bytes = width as usize * 4;
            let needed = abs_stride.saturating_mul(height as usize);
            if abs_stride >= row_bytes && (cur_len as usize) >= needed {
                let slice = std::slice::from_raw_parts(ptr_data, cur_len as usize);
                let bottom_up = stride < 0;
                let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
                for y in 0..height as usize {
                    let src_y = if bottom_up {
                        height as usize - 1 - y
                    } else {
                        y
                    };
                    let row = &slice[src_y * abs_stride..src_y * abs_stride + row_bytes];
                    // MFVideoFormat_RGB32 is BGRX in memory.
                    for px in row.as_chunks::<4>().0 {
                        rgb.push(px[2]);
                        rgb.push(px[1]);
                        rgb.push(px[0]);
                    }
                }
                RgbImage::from_raw(width, height, rgb)
            } else {
                None
            }
        } else {
            None
        };
        let _ = buf.Unlock();
        out
    }
}
