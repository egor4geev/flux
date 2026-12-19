use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

use crate::services::video::windows::{Gpu, Textures};

impl Textures {
    pub(in crate::services::video::windows) fn new(
        gpu: &Gpu,
        (width, height): (u32, u32),
    ) -> windows::core::Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let staging = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..desc
        };
        let (mut target, mut copy) = (None, None);
        // SAFETY: valid descriptions and out pointers.
        unsafe {
            gpu.device.CreateTexture2D(&desc, None, Some(&mut target))?;
            gpu.device
                .CreateTexture2D(&staging, None, Some(&mut copy))?;
        }
        let missing = || windows::core::Error::from(windows::Win32::Foundation::E_POINTER);
        Ok(Textures {
            size: (width, height),
            target: target.ok_or_else(missing)?,
            staging: copy.ok_or_else(missing)?,
        })
    }
}
