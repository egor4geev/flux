//! A player's thread: makes the engine, then pulls its frames and reads them back while there
//! are frames to pull.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{RECT, S_OK};
use windows::Win32::Graphics::Direct3D11::{D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFMediaEngine, IMFMediaEngineClassFactory, IMFMediaEngineEx,
    IMFMediaEngineNotify, MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MFARGB,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{BSTR, Interface};

use crate::services::video::windows::{
    Engine, Gpu, Notify, Shared, Textures, gpu, media_foundation,
};
use crate::services::video::{Frame, VideoOptions};
use crate::{MediaError, Playback};

/// Frames that can't be read in a row before the video fails.
const MAX_MISSES: u32 = 30;

/// A player's thread: makes the engine, then pulls frames while there are frames to pull, until
/// the player is dropped.
pub(in crate::services::video::windows) fn run(
    shared: Arc<Shared>,
    path: PathBuf,
    options: VideoOptions,
    ready: SyncSender<Result<(), MediaError>>,
) {
    // SAFETY: this thread's own COM, undone below.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    match open_engine(&shared, &path, options) {
        Ok(gpu) => {
            let _ = ready.send(Ok(()));
            drop(ready);
            pull_frames(&shared, &gpu);
        }
        Err(error) => {
            let _ = ready.send(Err(error));
        }
    }
    let engine = shared.engine.lock().unwrap().take();
    if let Some(engine) = engine {
        // SAFETY: the engine stops calling back and lets the decoder and the sound go.
        let _ = unsafe { engine.0.Shutdown() };
    }
    if com {
        // SAFETY: balances this thread's `CoInitializeEx`; its COM objects are released.
        unsafe { CoUninitialize() };
    }
}

/// Makes the engine (in `shared`) and gives it the file; the GPU it draws frames on.
fn open_engine(
    shared: &Arc<Shared>,
    path: &Path,
    options: VideoOptions,
) -> Result<Arc<Gpu>, MediaError> {
    let mf = media_foundation()?;
    let gpu = gpu()?;
    let unsupported = |what: &str, error: windows::core::Error| {
        MediaError::Unsupported(format!("Media Foundation: {what}: {error}"))
    };
    let notify: IMFMediaEngineNotify = Notify {
        shared: Arc::downgrade(shared),
    }
    .into();
    // SAFETY: COM calls with valid objects; the attributes hold what they're given.
    let engine = unsafe {
        let factory: IMFMediaEngineClassFactory =
            CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| unsupported("the media engine", error))?;
        let attributes = mf
            .attributes(3)
            .map_err(|error| unsupported("attributes", error))?;
        attributes
            .SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)
            .and_then(|()| attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &gpu.manager))
            .and_then(|()| {
                attributes.SetUINT32(
                    &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                    DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
                )
            })
            .map_err(|error| unsupported("attributes", error))?;
        let engine = factory
            .CreateInstance(0, &attributes)
            .map_err(|error| unsupported("the media engine", error))?;
        let _ = engine.SetMuted(options.muted);
        let _ = engine.SetLoop(options.looped);
        engine
    };
    // The callbacks find the engine from now on: the file is given after.
    *shared.engine.lock().unwrap() = Some(Engine(engine.clone()));
    // A byte stream of the file, not a URL: a path isn't parsed as one ('#', '%').
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: COM calls with valid objects; `wide` is a null-terminated path.
    unsafe {
        let stream = mf
            .file(&wide)
            .map_err(|error| MediaError::Io(std::io::Error::other(error.message())))?;
        let engine: IMFMediaEngineEx = engine
            .cast()
            .map_err(|error| unsupported("the media engine", error))?;
        let url = BSTR::from_wide(&wide[..wide.len() - 1]);
        engine
            .SetSourceFromByteStream(&stream, &url)
            .map_err(|error| MediaError::Format(format!("{error}")))?;
    }
    Ok(gpu)
}

/// Pulls the engine's new frames while it plays (or a paused one's frame is wanted), at twice
/// the video's rate; sleeps otherwise. Ends when the player is dropped.
fn pull_frames(shared: &Arc<Shared>, gpu: &Gpu) {
    let mut textures: Option<Textures> = None;
    // Frames that couldn't be read in a row: a passing failure is skipped, a lasting one fails.
    let mut misses = 0;
    loop {
        let (interval, size, seeked) = {
            let mut state = shared.state.lock().unwrap();
            loop {
                if state.closing {
                    return;
                }
                if state.still.is_some_and(|until| Instant::now() >= until) {
                    state.still = None;
                }
                if state.playback == Playback::Playing || state.still.is_some() {
                    break;
                }
                state = shared.wake.wait(state).unwrap();
            }
            let seeked = state.seeked && state.playback != Playback::Playing;
            state.seeked = false;
            (
                (state.frame_interval / 2).max(Duration::from_millis(4)),
                state.size,
                seeked,
            )
        };
        if let (Some(engine), Some(size)) = (shared.engine(), size) {
            let mut time = 0i64;
            // `OnVideoStreamTick` says "a new frame" with S_OK and "none" with S_FALSE, which
            // the binding's `Result` can't tell apart: called through the vtable.
            // SAFETY: a live engine, a valid out pointer.
            let tick = unsafe {
                (Interface::vtable(&engine.0).OnVideoStreamTick)(
                    Interface::as_raw(&engine.0),
                    &mut time,
                )
            };
            if tick == S_OK || seeked {
                match read_frame(gpu, &engine.0, &mut textures, size) {
                    Ok(frame) => {
                        misses = 0;
                        *shared.frame.lock().unwrap() = Some(frame);
                        let still = shared.state.lock().unwrap().still.take().is_some();
                        if still {
                            // The app asks a paused video for its frame when told.
                            shared.changed();
                        }
                    }
                    Err(error) => {
                        misses += 1;
                        if misses == MAX_MISSES {
                            shared.failed(format!("its frames can't be read: {error}"));
                        }
                    }
                }
            }
        }
        let state = shared.state.lock().unwrap();
        if !state.closing {
            let _ = shared.wake.wait_timeout(state, interval).unwrap();
        }
    }
}

/// The engine's current frame as BGRA pixels, rows top to bottom.
fn read_frame(
    gpu: &Gpu,
    engine: &IMFMediaEngine,
    textures: &mut Option<Textures>,
    size: (u32, u32),
) -> windows::core::Result<Frame> {
    if textures
        .as_ref()
        .is_none_or(|textures| textures.size != size)
    {
        *textures = None;
        *textures = Some(Textures::new(gpu, size)?);
    }
    let Some(textures) = textures.as_ref() else {
        unreachable!("made above");
    };
    let (width, height) = size;
    let rect = RECT {
        left: 0,
        top: 0,
        right: width as i32,
        bottom: height as i32,
    };
    let black = MFARGB {
        rgbBlue: 0,
        rgbGreen: 0,
        rgbRed: 0,
        rgbAlpha: u8::MAX,
    };
    let row = width as usize * 4;
    let mut bgra = Vec::with_capacity(row * height as usize);
    // SAFETY: live objects; the mapped memory is `RowPitch` × `height` bytes, read before
    // `Unmap`.
    unsafe {
        engine.TransferVideoFrame(&textures.target, None, &rect, Some(&black))?;
        gpu.context
            .CopyResource(&textures.staging, &textures.target);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context
            .Map(&textures.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let pitch = mapped.RowPitch as usize;
        let data = mapped.pData.cast::<u8>().cast_const();
        for y in 0..height as usize {
            bgra.extend_from_slice(std::slice::from_raw_parts(data.add(y * pitch), row));
        }
        gpu.context.Unmap(&textures.staging, 0);
    }
    // A video's alpha byte isn't defined: opaque.
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel[3] = u8::MAX;
    }
    Ok(Frame::Pixels {
        width,
        height,
        bgra,
    })
}
