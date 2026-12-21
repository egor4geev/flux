//! The parts of a memory report.

/// What a part of a process's memory is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryKind {
    /// What the program allocated: `malloc`'s zones (macOS), the process heaps (Windows).
    Heap,
    /// Graphics buffers mapped into the process: the windows' surfaces, the GPU's buffers, images.
    Graphics,
    /// Graphics the process owns but hasn't mapped: textures in the GPU's own memory (macOS).
    GraphicsUnmapped,
    /// Memory with no tag and no file behind it: WebAssembly's linear memories, compiled code,
    /// other mappings (macOS); the private memory outside the heaps (Windows).
    Anonymous,
    /// The threads' stacks.
    Stacks,
    /// Pages of the program and its libraries changed in memory (macOS).
    Code,
    /// The rest: what the other parts don't explain.
    Other,
}
