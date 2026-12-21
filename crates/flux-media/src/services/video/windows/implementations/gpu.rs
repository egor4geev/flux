use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
    D3D11CreateDevice, ID3D11Multithread,
};
use windows::Win32::Graphics::Dxgi::IDXGIAdapter;
use windows::core::Interface;

use crate::MediaError;
use crate::services::video::windows::{Gpu, media_foundation};

// SAFETY: a Direct3D 11 device is free-threaded; its immediate context is used by several threads
// (the engines', the players') with the device's multithread protection on.
unsafe impl Send for Gpu {}

unsafe impl Sync for Gpu {}

impl Gpu {
    pub(in crate::services::video::windows) fn new() -> Result<Gpu, MediaError> {
        let mf = media_foundation()?;
        let flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        let mut failure = None;
        // The GPU's decoders; else the system's software device (a machine without a GPU's
        // driver, a server).
        for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            let (mut device, mut context) = (None, None);
            // SAFETY: valid out pointers.
            let made = unsafe {
                D3D11CreateDevice(
                    None::<&IDXGIAdapter>,
                    driver,
                    HMODULE::default(),
                    flags,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
            };
            match (made, device, context) {
                (Ok(()), Some(device), Some(context)) => {
                    // SAFETY: COM calls with valid objects.
                    let manager = unsafe {
                        // The engine decodes on its threads while the players read frames.
                        let multithread: ID3D11Multithread = device.cast().map_err(|error| {
                            MediaError::Unsupported(format!("Direct3D 11: {error}"))
                        })?;
                        let _ = multithread.SetMultithreadProtected(true);
                        let (manager, token) = mf.dxgi_manager().map_err(|error| {
                            MediaError::Unsupported(format!("Media Foundation: {error}"))
                        })?;
                        manager.ResetDevice(&device, token).map_err(|error| {
                            MediaError::Unsupported(format!("Media Foundation: {error}"))
                        })?;
                        manager
                    };
                    return Ok(Gpu {
                        device,
                        context,
                        manager,
                    });
                }
                (made, _, _) => failure = made.err(),
            }
        }
        Err(MediaError::Unsupported(format!(
            "no Direct3D 11 device for video: {}",
            failure.map_or_else(|| "none made".to_string(), |error| error.message())
        )))
    }
}
