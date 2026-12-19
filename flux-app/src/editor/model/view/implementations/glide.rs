use std::time::Instant;

use crate::base::motion;
use crate::editor::model::view::Glide;

impl Glide {
    /// A glide from `from` to `to`; `None` if there is nowhere to go. A way longer than `limit`
    /// (about a screen) starts that far before the target: the view jumps most of a long way and
    /// glides the last screen, where the eye can follow the text.
    pub(crate) fn new(from: f32, to: f32, limit: f32, now: Instant) -> Option<Self> {
        let limit = limit.max(0.);
        let from = to + (from - to).clamp(-limit, limit);
        ((from - to).abs() >= 0.5).then_some(Self {
            from,
            to,
            since: now,
            shown: from,
        })
    }

    /// The glide of a frame whose autoscroll moved the view's destination from `destination` to
    /// `target`: a jump glides there from `shown`, what is on screen; anything else that moved it
    /// (the caret, typing) takes the view there at once; otherwise `glide` goes on.
    pub(crate) fn next(
        glide: Option<Glide>,
        destination: f32,
        target: f32,
        jump: bool,
        shown: f32,
        limit: f32,
        now: Instant,
    ) -> Option<Glide> {
        if target == destination {
            glide.map(|glide| Glide {
                to: destination,
                ..glide
            })
        } else if jump {
            Glide::new(shown, target, limit, now)
        } else {
            None
        }
    }

    /// The offset at `t`, the curve's value (0 → 1).
    fn offset(&self, t: f32) -> f32 {
        motion::lerp(self.from, self.to, t)
    }

    /// The offset at `now`, and whether the glide has ended (at once with animations off).
    pub(crate) fn at(&self, now: Instant) -> (f32, bool) {
        let (t, done) = motion::SCROLL.at(now.saturating_duration_since(self.since));
        (if done { self.to } else { self.offset(t) }, done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_long_glide_starts_a_screen_before_its_target() {
        let now = Instant::now();
        let down = Glide::new(0., 10_000., 600., now).unwrap();
        assert_eq!((down.from, down.to, down.shown), (9_400., 10_000., 9_400.));
        let up = Glide::new(10_000., 0., 600., now).unwrap();
        assert_eq!(up.from, 600.);
        // Within a screen, the whole way.
        assert_eq!(Glide::new(100., 500., 600., now).unwrap().from, 100.);
        // Nowhere to go: no glide.
        assert_eq!(Glide::new(300., 300.2, 600., now), None);
    }

    #[test]
    fn a_glide_moves_from_its_start_to_its_target_and_ends_there() {
        let now = Instant::now();
        let glide = Glide::new(100., 500., 600., now).unwrap();
        assert_eq!(glide.offset(0.), 100.);
        assert_eq!(glide.offset(motion::SCROLL.ease(0.5)), {
            100. + 400. * motion::SCROLL.ease(0.5)
        });
        assert_eq!(glide.offset(1.), 500.);
        // Past its duration (or with animations off) it is done, at its target.
        let late = now + motion::SCROLL.duration() + Duration::from_millis(1);
        assert_eq!(glide.at(late), (500., true));
    }

    #[test]
    fn a_new_jump_glides_on_from_what_is_on_screen() {
        let now = Instant::now();
        let glide = Glide::new(0., 400., 600., now).map(|glide| Glide {
            shown: 250.,
            ..glide
        });
        let next = Glide::next(glide, 400., 800., true, 250., 600., now).unwrap();
        assert_eq!((next.from, next.to), (250., 800.));
        // Its target already in view: the glide goes on as it was.
        assert_eq!(Glide::next(glide, 400., 400., true, 250., 600., now), glide);
        // The caret or typing moved the view: at once, no glide.
        assert_eq!(Glide::next(glide, 400., 430., false, 250., 600., now), None);
        // A document that got shorter pulls the target in.
        let pulled = Glide::next(glide, 380., 380., false, 250., 600., now).unwrap();
        assert_eq!(pulled.to, 380.);
    }
}
