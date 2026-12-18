/// A tab's place in the strip's content, as laid out: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::base::ui::tab_strip) struct Place {
    pub(in crate::base::ui::tab_strip) x: f32,
    pub(in crate::base::ui::tab_strip) y: f32,
    pub(in crate::base::ui::tab_strip) width: f32,
    pub(in crate::base::ui::tab_strip) height: f32,
}
