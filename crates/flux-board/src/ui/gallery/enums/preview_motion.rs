use gpui::{Bounds, Pixels};

#[derive(Default)]
pub(in crate::ui::gallery) enum PreviewMotion {
    #[default]
    Still,
    Opening {
        from: Option<Bounds<Pixels>>,
        opacity: f32,
    },
    Sliding {
        direction: f32,
    },
    Closing {
        id: String,
        to_card: bool,
        from: Option<Bounds<Pixels>>,
        opacity: f32,
    },
}
