/// This build's platform: `macos-aarch64`, `macos-x86_64` (later `linux-x86_64`…).
pub fn platform_key() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
