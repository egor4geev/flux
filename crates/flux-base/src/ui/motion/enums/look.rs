use crate::ui::motion::Appear;

pub(in crate::ui::motion) enum Look {
    Appear(Appear),
    Leaving(f32),
}
