use crate::editor::ui::scrollbar::Fnv;

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    pub(in crate::editor::ui::scrollbar) fn add(&mut self, value: usize) {
        self.0 = (self.0 ^ value as u64).wrapping_mul(0x0100_0000_01b3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_source_key_hash_depends_on_the_order() {
        let mut a = Fnv::default();
        a.add(1);
        a.add(2);
        let mut b = Fnv::default();
        b.add(2);
        b.add(1);
        assert_ne!(a.0, b.0);
    }
}
