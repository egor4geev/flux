/// Whose keys Flux uses: macOS's or Windows'. A value rather than `cfg!` so that the Windows keys
/// and labels are tested on a Mac too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOs {
    Mac,
    Windows,
}
