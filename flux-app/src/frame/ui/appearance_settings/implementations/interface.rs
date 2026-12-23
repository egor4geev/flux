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

/// The sizes to offer: the `steps`, and among them the one in use when the file holds another.
pub(in crate::frame::ui::appearance_settings) fn with_current(
    steps: &[f32],
    current: Option<f32>,
) -> Vec<f32> {
    let mut sizes = steps.to_vec();
    if let Some(current) = current
        && !sizes.contains(&current)
    {
        let place = sizes.partition_point(|size| *size < current);
        sizes.insert(place, current);
    }
    sizes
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

    #[test]
    fn a_size_of_the_file_stands_among_the_steps() {
        assert_eq!(with_current(&[12., 14.], None), [12., 14.]);
        assert_eq!(with_current(&[12., 14.], Some(14.)), [12., 14.]);
        assert_eq!(with_current(&[12., 14.], Some(12.5)), [12., 12.5, 14.]);
        assert_eq!(with_current(&[12., 14.], Some(30.)), [12., 14., 30.]);
    }
}
