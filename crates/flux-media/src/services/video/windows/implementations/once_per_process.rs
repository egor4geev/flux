//! What every player shares, made once per process: Media Foundation, the Direct3D 11 device.

use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{PCSTR, s, w};

use crate::MediaError;
use crate::services::video::windows::{
    CreateAttributes, CreateDxgiManager, CreateFile, Gpu, MediaFoundation, Proc, Startup,
};

/// Media Foundation, loaded and started once per process (never stopped: the process ends).
pub(in crate::services::video::windows) fn media_foundation()
-> Result<&'static MediaFoundation, MediaError> {
    static LOADED: OnceLock<Result<MediaFoundation, String>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            // SAFETY: the system's own DLL; the functions' types are its documented ones.
            unsafe {
                let module: HMODULE =
                    LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                        .map_err(|_| "Media Foundation isn't on this system".to_string())?;
                let find = |name: PCSTR| {
                    GetProcAddress(module, name)
                        .ok_or_else(|| "Media Foundation is incomplete here".to_string())
                };
                let startup = std::mem::transmute::<Proc, Startup>(find(s!("MFStartup"))?);
                let loaded = MediaFoundation {
                    create_attributes: std::mem::transmute::<Proc, CreateAttributes>(find(s!(
                        "MFCreateAttributes"
                    ))?),
                    create_dxgi_manager: std::mem::transmute::<Proc, CreateDxgiManager>(find(s!(
                        "MFCreateDXGIDeviceManager"
                    ))?),
                    create_file: std::mem::transmute::<Proc, CreateFile>(find(s!("MFCreateFile"))?),
                };
                startup(MF_VERSION, MFSTARTUP_LITE)
                    .ok()
                    .map_err(|error| format!("Media Foundation doesn't start: {error}"))?;
                Ok(loaded)
            }
        })
        .as_ref()
        .map_err(|error| MediaError::Unsupported(error.clone()))
}

/// The device every player shares: made once, and again if the GPU was reset or removed.
pub(in crate::services::video::windows) fn gpu() -> Result<Arc<Gpu>, MediaError> {
    static GPU: Mutex<Option<Arc<Gpu>>> = Mutex::new(None);
    let mut current = GPU.lock().unwrap();
    if let Some(gpu) = current.as_ref()
        // SAFETY: a plain call on a live device.
        && unsafe { gpu.device.GetDeviceRemovedReason() }.is_ok()
    {
        return Ok(gpu.clone());
    }
    let gpu = Arc::new(Gpu::new()?);
    *current = Some(gpu.clone());
    Ok(gpu)
}
