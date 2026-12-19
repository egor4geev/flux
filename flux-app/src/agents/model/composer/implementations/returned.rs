use std::sync::Arc;

use flux_agent::UserInput;
use gpui::{Image, ImageFormat};

use crate::agents::model::composer::Returned;

impl Returned {
    /// A message no field remembers (an edited one): its text and pictures as they went.
    pub fn of(input: &UserInput) -> Self {
        let images = input
            .images
            .iter()
            .filter_map(|image| {
                let format = ImageFormat::from_mime_type(&image.media_type)?;
                Some(Arc::new(Image::from_bytes(format, image.data.to_vec())))
            })
            .collect();
        Self {
            text: input.text.clone(),
            images,
            attachments: Vec::new(),
        }
    }
}
