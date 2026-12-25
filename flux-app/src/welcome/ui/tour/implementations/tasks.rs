use crate::welcome::ui::guide::Tour;
use crate::welcome::ui::tour::Tasks;

impl Tasks {
    /// The keys were pressed: the task is done, and the picture shows once more what they bring.
    pub fn try_task(&mut self, tour: Tour) {
        *self.tried.entry(tour).or_default() += 1;
    }

    /// How many times the keys were pressed: the task is done after the first.
    pub fn tried(&self, tour: Tour) -> usize {
        self.tried.get(&tour).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressing_the_keys_marks_only_their_task() {
        let mut tasks = Tasks::default();
        assert_eq!(tasks.tried(Tour::Git), 0);
        tasks.try_task(Tour::Git);
        tasks.try_task(Tour::Git);
        assert_eq!(tasks.tried(Tour::Git), 2);
        assert_eq!(tasks.tried(Tour::Code), 0);
    }
}
