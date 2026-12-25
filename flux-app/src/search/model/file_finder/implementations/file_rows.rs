use crate::search::model::file_finder::{FileRow, FileRows};

impl FileRows {
    pub(in crate::search) fn count(self) -> usize {
        match (self.recent, self.files) {
            (0, files) => files,
            (recent, 0) => recent + 1,
            (recent, files) => recent + files + 2,
        }
    }

    pub(in crate::search) fn at(self, index: usize) -> Option<FileRow> {
        if index >= self.count() {
            return None;
        }
        if self.recent == 0 {
            return Some(FileRow::File(index));
        }
        Some(match index.checked_sub(1) {
            None => FileRow::RecentHeading,
            Some(recent) if recent < self.recent => FileRow::Recent(recent),
            Some(below) if below == self.recent => FileRow::FilesHeading,
            Some(below) => FileRow::File(below - self.recent - 1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(recent: usize, files: usize) -> Vec<FileRow> {
        let rows = FileRows { recent, files };
        (0..rows.count() + 1)
            .filter_map(|index| rows.at(index))
            .collect()
    }

    #[test]
    fn recent_files_come_first_under_their_heading() {
        use FileRow::*;
        assert_eq!(
            rows(2, 1),
            [RecentHeading, Recent(0), Recent(1), FilesHeading, File(0)]
        );
        // Nothing else in the project: no empty group.
        assert_eq!(rows(1, 0), [RecentHeading, Recent(0)]);
        // Nothing recent: the files as they are.
        assert_eq!(rows(0, 2), [File(0), File(1)]);
        assert!(rows(0, 0).is_empty());
    }
}
