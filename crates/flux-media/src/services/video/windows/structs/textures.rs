use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

/// The textures a frame goes through: the engine draws it into `target` (BGRA, on the GPU), the
/// GPU copies it into `staging`, which is read.
pub(in crate::services::video::windows) struct Textures {
    pub(in crate::services::video::windows) size: (u32, u32),
    pub(in crate::services::video::windows) target: ID3D11Texture2D,
    pub(in crate::services::video::windows) staging: ID3D11Texture2D,
}
