use std::f32::consts::TAU;
use std::time::Duration;

use crate::base::api::Easing;
use crate::base::model::motion::{Curve, ease_out_cubic, enabled};
use crate::base::services::motion::slow_motion;

/// A spring counts as settled when it is this close to its target.
const SETTLED: f32 = 0.002;

impl Curve {
    pub const fn spring(response: f32, damping: f32) -> Self {
        Curve::Spring { response, damping }
    }

    pub const fn eased(duration: Duration, easing: Easing) -> Self {
        Curve::Ease { duration, easing }
    }

    /// How long the curve runs: a spring until it has settled.
    pub fn duration(self) -> Duration {
        self.natural_duration().mul_f32(slow_motion())
    }

    fn natural_duration(self) -> Duration {
        match self {
            Curve::Spring { response, damping } => {
                let omega = TAU / response.max(0.01);
                let seconds = if damping >= 1. {
                    // (1 + ωt)·e^(−ωt) falls under the threshold at ωt ≈ 8.4.
                    8.4 / omega
                } else {
                    -(SETTLED.ln()) / (damping.max(0.05) * omega)
                };
                Duration::from_secs_f32(seconds)
            }
            Curve::Ease { duration, .. } => duration,
        }
    }

    /// The value at `t`, the share of [`Curve::duration`] gone (0 → 1): from 0 to 1, a spring
    /// overshooting on the way.
    pub fn ease(self, t: f32) -> f32 {
        if t <= 0. {
            return 0.;
        }
        if t >= 1. {
            return 1.;
        }
        match self {
            Curve::Spring { response, damping } => {
                let time = t * self.natural_duration().as_secs_f32();
                let omega = TAU / response.max(0.01);
                if damping >= 1. {
                    1. - (-omega * time).exp() * (1. + omega * time)
                } else {
                    let damped = omega * (1. - damping * damping).sqrt();
                    let decay = (-damping * omega * time).exp();
                    1. - decay
                        * ((damped * time).cos() + damping * omega / damped * (damped * time).sin())
                }
            }
            Curve::Ease { easing, .. } => match easing {
                Easing::Linear => t,
                Easing::OutCubic => ease_out_cubic(t),
                Easing::OutQuint => 1. - (1. - t).powi(5),
                Easing::InOutCubic => {
                    if t < 0.5 {
                        4. * t * t * t
                    } else {
                        1. - (-2. * t + 2.).powi(3) / 2.
                    }
                }
            },
        }
    }

    /// The value `elapsed` after the start, and whether the curve is done.
    pub fn at(self, elapsed: Duration) -> (f32, bool) {
        let duration = self.duration();
        if !enabled() || duration.is_zero() || elapsed >= duration {
            return (1., true);
        }
        (
            self.ease(elapsed.as_secs_f32() / duration.as_secs_f32()),
            false,
        )
    }
}
