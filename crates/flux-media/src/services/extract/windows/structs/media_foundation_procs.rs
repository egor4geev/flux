use std::ffi::c_void;

use windows::Win32::Media::MediaFoundation::{IMFAttributes, IMFMediaType, IMFSourceReader};
use windows::core::{HRESULT, PCWSTR};

pub(in crate::services::extract::windows) type FnMfStartup =
    unsafe extern "system" fn(u32, u32) -> HRESULT;

pub(in crate::services::extract::windows) type FnMfCreateAttributes =
    unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;

pub(in crate::services::extract::windows) type FnMfCreateMediaType =
    unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT;

pub(in crate::services::extract::windows) type FnMfCreateSourceReaderFromUrl =
    unsafe extern "system" fn(PCWSTR, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT;

pub(in crate::services::extract::windows) struct MfProcs {
    pub(in crate::services::extract::windows) create_attributes: FnMfCreateAttributes,
    pub(in crate::services::extract::windows) create_media_type: FnMfCreateMediaType,
    pub(in crate::services::extract::windows) create_source_reader_from_url:
        FnMfCreateSourceReaderFromUrl,
}
