use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext};
use windows::Win32::Media::MediaFoundation::IMFDXGIDeviceManager;

/// The Direct3D 11 device the engines decode and convert frames on, with Media Foundation's
/// manager of it.
pub(in crate::services::video::windows) struct Gpu {
    pub(in crate::services::video::windows) device: ID3D11Device,
    pub(in crate::services::video::windows) context: ID3D11DeviceContext,
    pub(in crate::services::video::windows) manager: IMFDXGIDeviceManager,
}
