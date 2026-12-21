use crate::base::settings::UiStyle;
use crate::base::ui_scale;
use crate::i18n::tr;

/// The looks of the window, in the order of the page and of Quick Switch.
pub const STYLES: [UiStyle; 2] = [UiStyle::Islands, UiStyle::Flat];

/// A look's name.
pub fn style_name(style: UiStyle) -> &'static str {
    match style {
        UiStyle::Islands => tr("Islands"),
        UiStyle::Flat => tr("Flat"),
    }
}

/// The step of [`ui_scale::STEPS`] a scale is, if it is one (a hand-edited file may hold another).
pub(in crate::frame::ui::appearance_settings) fn scale_step(scale: f32) -> Option<usize> {
    ui_scale::STEPS
        .iter()
        .position(|step| (step - scale).abs() < 0.001)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Interface page marks the step the scale is; a scale between steps (a hand-edited
    /// settings file) marks none.
    #[test]
    fn the_scale_marks_its_step() {
        assert_eq!(
            scale_step(1.),
            ui_scale::STEPS.iter().position(|step| *step == 1.)
        );
        assert_eq!(
            scale_step(1.25),
            ui_scale::STEPS.iter().position(|step| *step == 1.25)
        );
        assert_eq!(scale_step(1.2500001), scale_step(1.25));
        assert_eq!(scale_step(1.05), None);
        assert_eq!(STYLES, [UiStyle::Islands, UiStyle::Flat]);
    }
}
