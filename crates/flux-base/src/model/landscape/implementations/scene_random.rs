use crate::model::landscape::SceneRandom;

impl SceneRandom {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next number, from 0 to 1 (Lehmer's generator, exact in integers).
    pub fn next(&mut self) -> f32 {
        const MODULUS: u64 = 2_147_483_647;
        self.state = self.state * 16_807 % MODULUS;
        (self.state as f64 / MODULUS as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let mut one = SceneRandom::new(79);
        let mut two = SceneRandom::new(79);
        let numbers: Vec<f32> = (0..100).map(|_| one.next()).collect();
        assert!(numbers.iter().all(|n| *n == two.next()));
        assert!(numbers.iter().all(|n| (0. ..=1.).contains(n)));
        // 79 · 16807 = 1327753.
        assert_eq!(numbers[0], (1_327_753_f64 / 2_147_483_647_f64) as f32);
    }
}
