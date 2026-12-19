use crate::editor::model::markdown_preview::Dimension;

impl Dimension {
    pub(in crate::editor::model::markdown_preview) fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        if let Some(percent) = value.strip_suffix('%') {
            return percent.trim().parse().ok().map(Dimension::Percent);
        }
        let number = value.strip_suffix("px").unwrap_or(value).trim();
        number
            .parse()
            .ok()
            .filter(|n: &f32| *n > 0.)
            .map(Dimension::Pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::model::markdown_preview::{Image, picture_box};

    #[test]
    fn pictures_fit_the_column() {
        let mut image = Image {
            src: "a.png".into(),
            alt: String::new(),
            width: None,
            height: None,
            link: None,
            size: Some((2400., 1600.)),
        };
        assert_eq!(picture_box(&image, 600.), (600., Some(400.)));
        image.width = Some(Dimension::Pixels(112.));
        image.size = Some((512., 512.));
        assert_eq!(picture_box(&image, 600.), (112., Some(112.)));
        image.width = Some(Dimension::Percent(50.));
        assert_eq!(picture_box(&image, 600.), (300., Some(300.)));
        image.size = None;
        image.height = Some(40.);
        assert_eq!(picture_box(&image, 600.), (300., Some(40.)));
    }
}
