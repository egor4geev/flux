use crate::search::model::file_finder::{FileRow, FileRows};

impl FileRows {
    fn prefix_len(self) -> usize {
        [self.recent, self.boards, self.other_boards]
            .into_iter()
            .filter(|&count| count > 0)
            .map(|count| count + 1)
            .sum()
    }

    pub(in crate::search) fn count(self) -> usize {
        let prefix = self.prefix_len();
        prefix + self.files + usize::from(prefix > 0 && self.files > 0)
    }

    pub(in crate::search) fn at(self, mut index: usize) -> Option<FileRow> {
        use FileRow::*;
        // Keep the most recent file on Enter, even when there are recent boards.
        for (len, heading) in [
            (self.recent, RecentHeading),
            (self.boards, BoardsHeading),
            (self.other_boards, OtherBoardsHeading),
        ] {
            if len == 0 {
                continue;
            }
            if index == 0 {
                return Some(heading);
            }
            index -= 1;
            if index < len {
                return Some(match heading {
                    RecentHeading => Recent(index),
                    OtherBoardsHeading => Board(self.boards + index),
                    _ => Board(index),
                });
            }
            index -= len;
        }
        if self.files > 0 && self.prefix_len() > 0 {
            if index == 0 {
                return Some(FilesHeading);
            }
            index -= 1;
        }
        (index < self.files).then_some(File(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(recent: usize, files: usize) -> Vec<FileRow> {
        let rows = FileRows {
            recent,
            files,
            ..FileRows::default()
        };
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

    #[test]
    fn groups_keep_distinct_indices_and_skip_absent_headings() {
        use FileRow::*;
        let mixed = FileRows {
            recent: 0,
            boards: 2,
            other_boards: 1,
            files: 1,
        };
        let collect = |rows: FileRows| {
            assert_eq!(rows.at(rows.count()), None);
            (0..rows.count())
                .map(|i| rows.at(i).unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            collect(mixed),
            [
                BoardsHeading,
                Board(0),
                Board(1),
                OtherBoardsHeading,
                Board(2),
                FilesHeading,
                File(0)
            ]
        );
        assert_eq!(
            collect(FileRows {
                boards: 0,
                files: 0,
                ..mixed
            }),
            [OtherBoardsHeading, Board(0)]
        );
        assert_eq!(
            collect(FileRows {
                recent: 1,
                other_boards: 0,
                ..mixed
            }),
            [
                RecentHeading,
                Recent(0),
                BoardsHeading,
                Board(0),
                Board(1),
                FilesHeading,
                File(0)
            ]
        );
        assert_eq!(collect(FileRows::default()), []);
    }
}
