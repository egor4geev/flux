//! `mfplat.dll` and `mfreadwrite.dll`, loaded and started once per process.

use std::sync::OnceLock;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{PCSTR, s, w};

use crate::MediaError;
use crate::services::extract::windows::{
    FnMfCreateAttributes, FnMfCreateMediaType, FnMfCreateSourceReaderFromUrl, FnMfStartup, MfProcs,
};

static MF_PROCS: OnceLock<Result<MfProcs, String>> = OnceLock::new();

pub(in crate::services::extract::windows) fn mf_procs() -> Result<&'static MfProcs, MediaError> {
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
