use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Font, Pixels, TextRun, WindowTextSystem};

use crate::editor::model::wrap::Measure;

impl std::fmt::Debug for Measure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Measure")
            .field("font", &self.font.family)
            .field("font_size", &self.font_size)
            .finish()
    }
}

impl Measure {
    pub fn new(text_system: Arc<WindowTextSystem>, font: Font, font_size: Pixels) -> Self {
        let mut measure = Self {
            text_system,
            font,
            font_size,
            ascii: [f32::NAN; 128],
            other: HashMap::new(),
            monospace: false,
        };
        // A proportional font differs on these; a monospace one doesn't.
        let space = measure.width(' ');
        measure.monospace = ['i', 'W', 'm', '.', '0']
            .into_iter()
            .all(|c| (measure.width(c) - space).abs() < 0.01);
        measure
    }

    pub(in crate::editor::model::wrap) fn is_for(&self, font: &Font, font_size: Pixels) -> bool {
        self.font == *font && self.font_size == font_size
    }

    /// The advance of `c` in the code font (or the font the system draws it with).
    pub fn width(&mut self, c: char) -> f32 {
        if (c as u32) < 128 {
            let known = self.ascii[c as usize];
            if !known.is_nan() {
                return known;
            }
            let width = self.compute(c);
            self.ascii[c as usize] = width;
            return width;
        }
        if let Some(&width) = self.other.get(&c) {
            return width;
        }
        let width = self.compute(c);
        self.other.insert(c, width);
        width
    }

    fn compute(&self, c: char) -> f32 {
        if c.is_control() {
            return 0.;
        }
        let mut buffer = [0; 4];
        let text = c.encode_utf8(&mut buffer);
        let run = TextRun {
            len: text.len(),
            font: self.font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        f32::from(
            self.text_system
                .layout_line(text, self.font_size, &[run], None)
                .width,
        )
    }
}
