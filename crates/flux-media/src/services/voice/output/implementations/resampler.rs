use crate::services::voice::output::Resampler;

impl Resampler {
    pub fn new(from: u32, to: u32) -> Option<Self> {
        (from != to).then(|| Resampler {
            step: f64::from(from) / f64::from(to),
            history: [0.0; 4],
            phase: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.history = [0.0; 4];
        self.phase = 0.0;
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        let mut output = Vec::with_capacity((input.len() as f64 / self.step) as usize + 2);
        for &sample in input {
            self.history = [self.history[1], self.history[2], self.history[3], sample];
            while self.phase < 1.0 {
                let [y0, y1, y2, y3] = self.history;
                let t = self.phase as f32;
                let value = y1
                    + 0.5
                        * t
                        * (y2 - y0
                            + t * (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3
                                + t * (3.0 * (y1 - y2) + y3 - y0)));
                output.push(value);
                self.phase += self.step;
            }
            self.phase -= 1.0;
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 48 kHz to 44.1 kHz: as many samples as the rates say, and the same tone.
    #[test]
    fn resamples_a_tone() {
        let tone =
            |rate: f64, n: usize| (1000.0 * 2.0 * std::f64::consts::PI * n as f64 / rate).sin();
        let input: Vec<f32> = (0..48_000).map(|n| tone(48_000.0, n) as f32).collect();
        let mut resampler = Resampler::new(48_000, 44_100).unwrap();
        let mut output = Vec::new();
        for chunk in input.chunks(480) {
            output.extend(resampler.process(chunk));
        }
        assert!(
            (output.len() as i64 - 44_100).abs() <= 2,
            "{}",
            output.len()
        );
        // The output lags the input by two samples of 48 kHz: the interpolation's history.
        let lag = 2.0;
        let error = output[100..44_000]
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                let n = (index + 100) as f64;
                let expected =
                    (1000.0 * 2.0 * std::f64::consts::PI * (n / 44_100.0 - lag / 48_000.0)).sin();
                (f64::from(*sample) - expected).abs()
            })
            .fold(0.0, f64::max);
        assert!(error < 0.01, "off by {error}");
        assert!(Resampler::new(48_000, 48_000).is_none());
    }
}
