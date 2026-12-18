use crate::model::content::{Palette, Rgb};

impl Palette {
    /// The color with an index of the 256-color table: the 16 ANSI colors, the 6×6×6 cube, the
    /// 24-step gray ramp.
    pub fn indexed(&self, index: u8) -> Rgb {
        match index {
            0..16 => self.ansi[index as usize],
            16..232 => {
                let i = index - 16;
                let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
                Rgb::new(level(i / 36), level(i / 6 % 6), level(i % 6))
            }
            _ => {
                let gray = 8 + (index - 232) * 10;
                Rgb::new(gray, gray, gray)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_cube_and_gray_ramp() {
        let palette = Palette::default();
        assert_eq!(palette.indexed(1), palette.ansi[1]);
        assert_eq!(palette.indexed(16), Rgb::new(0, 0, 0));
        assert_eq!(palette.indexed(21), Rgb::new(0, 0, 255));
        assert_eq!(palette.indexed(196), Rgb::new(255, 0, 0));
        assert_eq!(palette.indexed(232), Rgb::new(8, 8, 8));
        assert_eq!(palette.indexed(255), Rgb::new(238, 238, 238));
    }
}
