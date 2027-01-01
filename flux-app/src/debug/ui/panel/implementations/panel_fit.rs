use crate::debug::ui::panel::{DriverFit, PanelFit};

/// The parts take turns in a panel narrower than this.
const COLUMNS: f32 = 820.;

const ADAPTER: f32 = 600.;

const WORD: f32 = 480.;

/// Who drives the program takes its place in the bar, and the rest gives way in this order: the
/// name of what is debugged, the chat's title, the debugger's name, the words on the chat's button,
/// where the program stands, the words on the button that takes over, the word "Debug",
/// the words of who drives it, the word of the state.
const DRIVEN_TITLE: f32 = 1200.;
const DRIVEN_WHOLE: f32 = 1080.;
const DRIVEN_ADAPTER: f32 = 980.;
const DRIVEN_CHAT: f32 = 860.;
const DRIVEN_PLACE: f32 = 750.;
const DRIVEN_HAND: f32 = 710.;
const DRIVEN_WORD: f32 = 600.;
const DRIVEN_SHORT: f32 = 530.;
const DRIVEN_STATE: f32 = 440.;
/// All the signs take 376.
const DRIVEN_TIGHT: f32 = 380.;

/// The calls are no narrower than this, and leave the values as much as they need.
const LEFT_MIN: f32 = 215.;
const RIGHT_MIN: f32 = 360.;

impl PanelFit {
    /// `driven` — an agent has started the program, and the bar says who drives it.
    pub(in crate::debug::ui::panel) fn of(width: f32, driven: bool) -> Self {
        let from = |alone: f32, beside: f32| width >= if driven { beside } else { alone };
        Self {
            columns: width >= COLUMNS,
            title: from(COLUMNS, DRIVEN_TITLE),
            adapter: from(ADAPTER, DRIVEN_ADAPTER),
            word: from(WORD, DRIVEN_WORD),
            state: from(0., DRIVEN_STATE),
            place: from(0., DRIVEN_PLACE),
            driver: match width {
                DRIVEN_WHOLE.. => DriverFit::Whole,
                DRIVEN_SHORT.. => DriverFit::Short,
                _ => DriverFit::Sign,
            },
            chat: width >= DRIVEN_CHAT,
            hand: width >= DRIVEN_HAND,
            tight: driven && width < DRIVEN_TIGHT,
        }
    }

    /// How wide the left column is with `share` of a panel `width` wide.
    pub(in crate::debug::ui::panel) fn left_width(width: f32, share: f32) -> f32 {
        let most = (width - RIGHT_MIN).max(LEFT_MIN);
        (width * share).clamp(LEFT_MIN, most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calls_keep_their_least_width_and_leave_some_to_the_values() {
        assert_eq!(PanelFit::left_width(1000., 0.36), 360.);
        assert_eq!(PanelFit::left_width(1000., 0.05), 215.);
        assert_eq!(PanelFit::left_width(1000., 0.95), 640.);
        assert_eq!(PanelFit::left_width(400., 0.5), 215.);
    }

    #[test]
    fn a_narrowing_panel_loses_the_columns_first_and_the_words_next() {
        let fit = [1200., 819., 599., 400.].map(|width| {
            let fit = PanelFit::of(width, false);
            assert!(fit.place && fit.state);
            (fit.columns, fit.adapter, fit.word)
        });
        assert_eq!(
            fit,
            [
                (true, true, true),
                (false, true, true),
                (false, false, true),
                (false, false, false),
            ]
        );
    }

    #[test]
    fn beside_who_drives_the_adapter_goes_first_then_the_chats_words_then_the_place() {
        let given = [1000., 913., 800., 740., 640., 560., 400.].map(|width| {
            let fit = PanelFit::of(width, true);
            let words = [fit.adapter, fit.chat, fit.place, fit.hand, fit.word];
            (words.map(u8::from), fit.driver)
        });
        let (short, sign) = (DriverFit::Short, DriverFit::Sign);
        assert_eq!(
            given,
            [
                ([1, 1, 1, 1, 1], short),
                ([0, 1, 1, 1, 1], short),
                ([0, 0, 1, 1, 1], short),
                ([0, 0, 0, 1, 1], short),
                ([0, 0, 0, 0, 1], short),
                ([0, 0, 0, 0, 0], short),
                ([0, 0, 0, 0, 0], sign),
            ]
        );
        assert!(PanelFit::of(450., true).state && !PanelFit::of(393., true).state);
    }

    #[test]
    fn the_narrowest_panel_has_no_room_for_all_the_signs_beside_an_agent() {
        // At 200 % the panel of a small window is 294 wide.
        let tight = [400., 380., 379., 294.].map(|width| PanelFit::of(width, true).tight);
        assert_eq!(tight, [false, false, true, true]);
        assert!(!PanelFit::of(294., false).tight);
    }
}
