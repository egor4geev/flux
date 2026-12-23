use crate::base::components::{STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT};
use crate::search::model::project_search::{PreviewPlace, SearchFrame};

const TOP_SHARE: f32 = 0.08;

const TOP_MAX: f32 = 72.;

const TOP_MIN: f32 = TITLE_BAR_HEIGHT + 4.;

/// What stays free at the sides and under the window.
const MARGIN: f32 = 16.;

const WIDTH: f32 = 860.;

const HEIGHT: f32 = 680.;

/// With the preview beside the results the window is wider and lower; Flux is at least this wide.
const WIDE_WIDTH: f32 = 1220.;

const WIDE_HEIGHT: f32 = 640.;

const WIDE_FROM: f32 = 1400.;

/// The preview needs this height of the search window.
const PREVIEW_FROM: f32 = 380.;

impl SearchFrame {
    /// For a window of Flux `width` × `height`.
    pub(in crate::search) fn new(width: f32, height: f32) -> Self {
        let top = (height * TOP_SHARE).clamp(TOP_MIN, TOP_MAX);
        let wide = width >= WIDE_FROM;
        let (own_width, own_height) = match wide {
            true => (WIDE_WIDTH, WIDE_HEIGHT),
            false => (WIDTH, HEIGHT),
        };
        let height = own_height.min(height - top - STATUS_BAR_HEIGHT - MARGIN);
        Self {
            top: top - TITLE_BAR_HEIGHT,
            width: own_width.min(width - 2. * MARGIN),
            height,
            preview: match (wide, height < PREVIEW_FROM) {
                (true, _) => PreviewPlace::Beside,
                (false, true) => PreviewPlace::Hidden,
                (false, false) => PreviewPlace::Below,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_goes_where_there_is_room() {
        let frame = SearchFrame::new(1240., 820.);
        assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
        assert_eq!(frame.preview, PreviewPlace::Below);
        let wide = SearchFrame::new(1728., 1080.);
        assert_eq!(wide.width, WIDE_WIDTH);
        assert_eq!(wide.preview, PreviewPlace::Beside);
        // A large interface scale makes the window small.
        let small = SearchFrame::new(620., 410.);
        assert_eq!(small.width, 588.);
        assert!(small.top + TITLE_BAR_HEIGHT + small.height < 410.);
        assert_eq!(small.preview, PreviewPlace::Hidden);
    }
}
