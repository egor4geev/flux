use gpui::Hsla;

use crate::base::model::motion::{Animatable, lerp};

impl Animatable for f32 {
    fn lerp(from: Self, to: Self, t: f32) -> Self {
        lerp(from, to, t)
    }
}

impl Animatable for (f32, f32) {
    fn lerp(from: Self, to: Self, t: f32) -> Self {
        (lerp(from.0, to.0, t), lerp(from.1, to.1, t))
    }
}

impl Animatable for [f32; 4] {
    fn lerp(from: Self, to: Self, t: f32) -> Self {
        std::array::from_fn(|i| lerp(from[i], to[i], t))
    }
}

impl Animatable for Hsla {
    /// Mixed as straight-alpha RGBA; a transparent end fades only the other one's alpha.
    fn lerp(from: Self, to: Self, t: f32) -> Self {
        mix(from, to, t)
    }
}

/// `from` and `to` mixed at `t` (0..1): straight alpha, a transparent end taking the other's color.
pub fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    if t == 0. {
        return from;
    }
    if t == 1. {
        return to;
    }
    let (mut a, mut b) = (from.to_rgb(), to.to_rgb());
    if a.a == 0. {
        a = gpui::Rgba { a: 0., ..b };
    } else if b.a == 0. {
        b = gpui::Rgba { a: 0., ..a };
    }
    let alpha = lerp(a.a, b.a, t);
    let channel = |x: f32, y: f32| {
        if alpha <= 0. {
            lerp(x, y, t)
        } else {
            ((x * a.a + (y * b.a - x * a.a) * t) / alpha).clamp(0., 1.)
        }
    };
    Hsla::from(gpui::Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_mix_through_transparent_by_alpha() {
        let white = Hsla::white().opacity(0.06);
        let mid = mix(Hsla::transparent_black(), white, 0.5);
        assert!((mid.a - 0.03).abs() < 0.001);
        // The color is the visible end's, not a gray halfway to black.
        assert!(mid.l > 0.99);
    }
}
