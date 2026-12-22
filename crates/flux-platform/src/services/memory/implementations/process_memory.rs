use crate::services::memory::{MemoryKind, ProcessMemory};

impl ProcessMemory {
    /// Sorts `parts` (zeros dropped) and adds what is left of `parts_of` as `Other`.
    #[cfg(any(target_os = "macos", windows, test))]
    pub(in crate::services::memory) fn with_parts(
        mut self,
        parts: impl IntoIterator<Item = (MemoryKind, u64)>,
    ) -> Self {
        let mut parts: Vec<(MemoryKind, u64)> =
            parts.into_iter().filter(|(_, bytes)| *bytes > 0).collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.1));
        let sum: u64 = parts.iter().map(|(_, bytes)| bytes).sum();
        self.excess = sum.saturating_sub(self.parts_of);
        parts.push((MemoryKind::Other, self.parts_of.saturating_sub(sum)));
        self.parts = parts;
        self
    }

    /// The bytes of a part, zero when there's none.
    pub fn part(&self, kind: MemoryKind) -> u64 {
        self.parts
            .iter()
            .filter(|(part, _)| *part == kind)
            .map(|(_, bytes)| bytes)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_is_other_and_an_excess_is_kept() {
        let memory = ProcessMemory {
            total: 100,
            parts_of: 100,
            ..ProcessMemory::default()
        }
        .with_parts([
            (MemoryKind::Heap, 30),
            (MemoryKind::Graphics, 50),
            (MemoryKind::Stacks, 0),
        ]);
        assert_eq!(
            memory.parts,
            [
                (MemoryKind::Graphics, 50),
                (MemoryKind::Heap, 30),
                (MemoryKind::Other, 20)
            ]
        );
        assert_eq!(memory.excess, 0);
        let over = ProcessMemory {
            parts_of: 10,
            ..ProcessMemory::default()
        }
        .with_parts([(MemoryKind::Heap, 12)]);
        assert_eq!(over.part(MemoryKind::Other), 0);
        assert_eq!(over.excess, 2);
    }
}
