/// `mach-o/loader.h`: a 64-bit segment.
#[repr(C)]
pub(in crate::services::memory) struct SegmentCommand64 {
    _cmd: u32,
    _cmdsize: u32,
    _segname: [u8; 16],
    pub(in crate::services::memory) vmaddr: u64,
    pub(in crate::services::memory) vmsize: u64,
    _fileoff: u64,
    _filesize: u64,
    _maxprot: i32,
    pub(in crate::services::memory) initprot: i32,
    _nsects: u32,
    _flags: u32,
}
