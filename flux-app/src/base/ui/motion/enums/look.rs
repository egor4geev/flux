use crate::base::ui::motion::Appear;

pub(in crate::base::ui::motion) enum Look {
    Appear(Appear),
    Leaving(f32),
}
