use std::ffi::c_void;

use windows::Win32::Media::MediaFoundation::{MF_FILE_ACCESSMODE, MF_FILE_FLAGS, MF_FILE_OPENMODE};
use windows::core::{HRESULT, PCWSTR};

/// A function as `GetProcAddress` finds it, and the ones it is turned into (`mfapi.h`).
pub(in crate::services::video::windows) type Proc = unsafe extern "system" fn() -> isize;

pub(in crate::services::video::windows) type Startup =
    unsafe extern "system" fn(u32, u32) -> HRESULT;

pub(in crate::services::video::windows) type CreateAttributes =
    unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;

pub(in crate::services::video::windows) type CreateDxgiManager =
    unsafe extern "system" fn(*mut u32, *mut *mut c_void) -> HRESULT;

pub(in crate::services::video::windows) type CreateFile = unsafe extern "system" fn(
    MF_FILE_ACCESSMODE,
    MF_FILE_OPENMODE,
    MF_FILE_FLAGS,
    PCWSTR,
    *mut *mut c_void,
) -> HRESULT;

/// Media Foundation's few functions Flux calls, looked up in `mfplat.dll` at run time.
pub(in crate::services::video::windows) struct MediaFoundation {
    pub(in crate::services::video::windows) create_attributes: CreateAttributes,
    pub(in crate::services::video::windows) create_dxgi_manager: CreateDxgiManager,
    pub(in crate::services::video::windows) create_file: CreateFile,
}
