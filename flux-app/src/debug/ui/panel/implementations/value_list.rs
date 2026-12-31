use flux_dap::VariableRow;

use crate::debug::Session;
use crate::debug::ui::panel::ValueRow;

impl ValueRow {
    /// How many rows there are: the variables, the title over the watches, the watches, the field.
    pub(in crate::debug::ui::panel) fn count(variables: usize, watches: usize) -> usize {
        variables + watches + 2
    }

    pub(in crate::debug::ui::panel) fn at(index: usize, variables: usize, watches: usize) -> Self {
        if index < variables {
            Self::Variable(index)
        } else if index == variables {
            Self::Watches
        } else if index - variables <= watches {
            Self::Watch(index - variables - 1)
        } else {
            Self::AddWatch
        }
    }

    pub(in crate::debug::ui::panel) fn row(self, session: &Session) -> Option<&VariableRow> {
        match self {
            Self::Variable(index) => session.variables().nth(index),
            Self::Watch(index) => session.watches().get(index),
            Self::Watches | Self::AddWatch => None,
        }
    }
}

/// Which of the watched expressions a row is, when it is one and not a part of its value.
pub(super) fn watch_of(row: &VariableRow) -> Option<usize> {
    match row.path.0.as_slice() {
        [(kind, usize::MAX), (_, index)] if kind == "watch" => Some(*index),
        _ => None,
    }
}

/// How deep a row is, from 0.
pub(super) fn depth(row: &VariableRow) -> usize {
    // Under a scope; under a watch or an answer, whose paths have a word of their own first.
    let own = row.path.0.first().is_some_and(|(_, at)| *at == usize::MAX);
    row.path.0.len().saturating_sub(if own { 2 } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_go_from_the_variables_to_the_field() {
        let rows: Vec<_> = (0..ValueRow::count(2, 1))
            .map(|index| ValueRow::at(index, 2, 1))
            .collect();
        assert_eq!(
            rows,
            [
                ValueRow::Variable(0),
                ValueRow::Variable(1),
                ValueRow::Watches,
                ValueRow::Watch(0),
                ValueRow::AddWatch,
            ]
        );
        assert_eq!(ValueRow::at(1, 0, 0), ValueRow::AddWatch);
    }
}
