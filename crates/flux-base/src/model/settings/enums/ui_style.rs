/// The look of the window (Settings → Appearance → Interface, part 10.4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UiStyle {
    /// Islands on glass: rounded panels with gaps on the window's blurred frame (since the
    /// redesign of 2026-10-08).
    #[default]
    Islands,
    /// Flat panels edge to edge, divided by lines, on an opaque window (as before the redesign,
    /// and as the classic look of JetBrains IDEs).
    Flat,
}
