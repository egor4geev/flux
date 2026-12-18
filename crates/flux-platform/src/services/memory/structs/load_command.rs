/// `mach-o/loader.h`: what every load command starts with.
#[repr(C)]
pub(in crate::services::memory) struct LoadCommand {
    pub(in crate::services::memory) cmd: u32,
    pub(in crate::services::memory) cmdsize: u32,
}
