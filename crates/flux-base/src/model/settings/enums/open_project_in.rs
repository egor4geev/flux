/// Where another project opens: asked each time (with "Don't ask again", which remembers the
/// answer here), or always in this window or a new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenProjectIn {
    #[default]
    Ask,
    ThisWindow,
    NewWindow,
}
