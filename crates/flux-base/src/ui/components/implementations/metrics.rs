use gpui::App;

use crate::settings::{self, Density, UiStyle};
use crate::ui::components::{GAP, Metrics, RADIUS_LG};

/// The geometry the settings choose now.
pub fn metrics(cx: &App) -> Metrics {
    Metrics::new(
        settings::density(cx),
        settings::icon_size(cx),
        settings::ui_style(cx),
    )
}

impl Metrics {
    pub fn new(density: Density, icon_size: f32, style: UiStyle) -> Self {
        let (row, tab_strip, tab, status_bar) = match density {
            Density::Spacious => (30., 42., 34., 29.),
            Density::Compact => (23., 31., 25., 24.),
        };
        let (gap, island_radius) = match style {
            UiStyle::Islands => (GAP, RADIUS_LG),
            UiStyle::Flat => (0., 0.),
        };
        Self {
            row,
            tab_strip,
            tab,
            status_bar,
            gap,
            island_radius,
            strip_icon: icon_size,
            strip_button: icon_size + 15.,
            strip: icon_size + 26.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{ICON_SIZE, ICON_SIZES};

    #[test]
    fn the_button_of_a_strip_stays_large_around_a_small_icon() {
        let native = Metrics::new(Density::Spacious, ICON_SIZE, UiStyle::Islands);
        assert_eq!((native.strip_button, native.strip), (31., 42.));
        for density in [Density::Spacious, Density::Compact] {
            let small = Metrics::new(density, *ICON_SIZES.start(), UiStyle::Flat);
            assert!(small.strip_button >= 24., "{small:?}");
            assert!(small.strip > small.strip_button);
            assert!(small.tab < small.tab_strip);
            assert_eq!((small.gap, small.island_radius), (0., 0.));
        }
    }
}
