use crate::model::position::Rng;

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    /// Random text over an alphabet heavy in line breaks and multi-unit characters.
    pub(crate) fn text(&mut self, max_len: usize) -> String {
        const PIECES: &[&str] = &[
            "a", "b", "z", " ", "\n", "\r\n", "\r", "é", "Я", "😀", "\u{2028}", "\u{c}", "\u{85}",
            "\u{b}", "\u{2029}", "\t",
        ];
        let len = self.below(max_len + 1);
        (0..len).map(|_| PIECES[self.below(PIECES.len())]).collect()
    }
}
