/// Semantic text color role (`:green[…]`, `:red[…]`, `:orange[…]`, `:blue[…]`, `:violet[…]`,
/// `:gray[…]`). The actual shade comes from the active theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextColor {
    Green,
    Red,
    Orange,
    Blue,
    Violet,
    Gray,
}
