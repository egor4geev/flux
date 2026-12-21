use gpui::Hsla;

/// A color without the glass's transparency: the picture sits on the guide's island, so it is
/// drawn opaque.
pub fn opaque(color: Hsla) -> Hsla {
    Hsla { a: 1., ..color }
}

/// `color` laid over `under` (both made opaque where the theme's glass lets the desktop through):
/// what a translucent token looks like on the surface it is drawn on.
pub fn opaque_over(color: Hsla, under: Hsla) -> Hsla {
    let top = color.to_rgb();
    let bottom = opaque(under).to_rgb();
    let mix = |a: f32, b: f32| a * top.a + b * (1. - top.a);
    gpui::Rgba {
        r: mix(top.r, bottom.r),
        g: mix(top.g, bottom.g),
        b: mix(top.b, bottom.b),
        a: 1.,
    }
    .into()
}
