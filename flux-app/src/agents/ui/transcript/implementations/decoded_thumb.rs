use crate::agents::ui::transcript::DecodedThumb;

impl DecodedThumb {
    pub(in crate::agents::ui::transcript) fn tag(&self) -> u8 {
        match self {
            DecodedThumb::Loading => 1,
            // The same size whether decoded or not: the item isn't measured again.
            DecodedThumb::Ready { .. }
            | DecodedThumb::Released { .. }
            | DecodedThumb::Reloading { .. } => 2,
            DecodedThumb::Failed => 3,
        }
    }
}
