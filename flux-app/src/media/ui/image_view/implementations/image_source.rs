use std::path::Path;

use gpui::{Context, Window};

use crate::media::model::image_view::ImageSource;
use crate::media::services::image_view::{default_save_directory, save_to};

impl ImageSource {
    pub(in crate::media::ui::image_view) fn name(&self) -> String {
        match self {
            ImageSource::File(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            ImageSource::Bytes { name, .. } => name.clone(),
        }
    }

    fn save_to(&self, target: &Path) -> std::io::Result<()> {
        save_to(self, target)
    }

    pub(crate) fn save_as<V: 'static>(self, window: &mut Window, cx: &mut Context<V>) {
        let target = cx.prompt_for_new_path(&default_save_directory(), Some(&self.name()));
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(Some(target))) = target.await {
                let saved = cx
                    .background_executor()
                    .spawn(async move { self.save_to(&target) })
                    .await;
                if let Err(error) = saved {
                    log::warn!("couldn't save the image: {error}");
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn save_as_preserves_image_bytes_and_the_original_file() {
        let dir = std::env::temp_dir().join(format!("flux-image-save-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let data = b"\x89PNG\r\n\x1a\n\0\xff";
        let image = ImageSource::Bytes {
            name: "снимок.png".into(),
            media_type: "image/png".into(),
            data: Arc::from(data.as_slice()),
        };
        let original = dir.join(image.name());
        let copy = dir.join("copy.png");
        image.save_to(&original).unwrap();
        let file = ImageSource::File(original.clone());
        file.save_to(&original).unwrap();
        file.save_to(&copy).unwrap();
        assert_eq!(std::fs::read(&original).unwrap(), data);
        assert_eq!(std::fs::read(&copy).unwrap(), data);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
