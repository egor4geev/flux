/// `mach-o/loader.h`: the 64-bit header (the load commands follow it).
#[repr(C)]
pub(in crate::services::memory) struct MachHeader64 {
    _magic: u32,
    _cputype: i32,
    _cpusubtype: i32,
    _filetype: u32,
    pub(in crate::services::memory) ncmds: u32,
    _sizeofcmds: u32,
    _flags: u32,
    _reserved: u32,
}
