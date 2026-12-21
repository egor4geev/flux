/// When a Copy button ([`copy_button`](crate::ui::components::implementations::buttons::copy_button)) was last pressed, kept by its view.
#[derive(Clone, Copy, Debug, Default)]
pub struct Copied(pub(in crate::ui::components) Option<std::time::Instant>);
