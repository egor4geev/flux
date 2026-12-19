use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFByteStream, IMFDXGIDeviceManager, MF_ACCESSMODE_READ, MF_FILEFLAGS_NONE,
    MF_OPENMODE_FAIL_IF_NOT_EXIST,
};
use windows::core::{Interface, PCWSTR};

use crate::services::video::windows::MediaFoundation;

impl MediaFoundation {
    pub(in crate::services::video::windows) fn attributes(
        &self,
        size: u32,
    ) -> windows::core::Result<IMFAttributes> {
        let mut raw = std::ptr::null_mut();
        // SAFETY: the out pointer gets a new reference, owned by the result.
        unsafe {
            (self.create_attributes)(&mut raw, size).ok()?;
            Ok(IMFAttributes::from_raw(raw))
        }
    }

    pub(in crate::services::video::windows) fn dxgi_manager(
        &self,
    ) -> windows::core::Result<(IMFDXGIDeviceManager, u32)> {
        let (mut raw, mut token) = (std::ptr::null_mut(), 0u32);
        // SAFETY: as above.
        unsafe {
            (self.create_dxgi_manager)(&mut token, &mut raw).ok()?;
            Ok((IMFDXGIDeviceManager::from_raw(raw), token))
        }
    }

    /// A byte stream reading the file at `path` (UTF-16, null-terminated).
    pub(in crate::services::video::windows) fn file(
        &self,
        path: &[u16],
    ) -> windows::core::Result<IMFByteStream> {
        assert_eq!(path.last(), Some(&0), "a null-terminated path");
        let mut raw = std::ptr::null_mut();
        // SAFETY: as above; `path` is null-terminated.
        unsafe {
            (self.create_file)(
                MF_ACCESSMODE_READ,
                MF_OPENMODE_FAIL_IF_NOT_EXIST,
                MF_FILEFLAGS_NONE,
                PCWSTR(path.as_ptr()),
                &mut raw,
            )
            .ok()?;
            Ok(IMFByteStream::from_raw(raw))
        }
    }
}
