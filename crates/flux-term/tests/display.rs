//! A terminal without a program: text given to it is shown as a program's output would be, and
//! nothing it says reaches the outside.

use flux_term::{
    Content, GridPoint, LinkTarget, TermSize, Terminal, TerminalEvent, TerminalEvents,
    TerminalOptions,
};
use futures::{FutureExt, StreamExt};

fn display(columns: u16) -> (Terminal, TerminalEvents) {
    Terminal::display(&TerminalOptions {
        size: TermSize {
            columns,
            rows: 6,
            ..TermSize::default()
        },
        ..TerminalOptions::default()
    })
}

/// The visible text, row by row (trailing blanks trimmed), without the empty rows at the end.
fn screen(content: &Content) -> Vec<String> {
    let mut rows = vec![vec![' '; content.columns]; content.rows];
    for cell in &content.cells {
        rows[cell.row][cell.column] = cell.c;
    }
    let mut rows: Vec<String> = rows
        .into_iter()
        .map(|row| row.into_iter().collect::<String>().trim_end().to_string())
        .collect();
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

#[test]
fn text_is_shown_line_by_line_without_a_cursor() {
    let (terminal, mut events) = display(20);
    assert!(terminal.is_display());
    assert_eq!(terminal.shell_pid(), 0);
    terminal.feed("one\ntwo ");
    terminal.feed("and \x1b[31mred\x1b[0m\r\nthree\n");
    let content = terminal.content();
    assert_eq!(screen(&content), ["one", "two and red", "three"]);
    assert!(content.cursor.is_none());
    let color = |column| {
        let cell = content
            .cells
            .iter()
            .find(|cell| (cell.row, cell.column) == (1, column))
            .unwrap();
        cell.fg
    };
    assert_ne!(color(8), color(0));
    // The redraw is asked for once, however much text came.
    assert_eq!(
        events.next().now_or_never(),
        Some(Some(TerminalEvent::Wakeup))
    );
    assert_eq!(events.next().now_or_never(), None);
}

#[test]
fn what_the_text_asks_of_a_terminal_is_for_nobody() {
    let (terminal, mut events) = display(20);
    // A title, a bell, the clipboard, the cursor's position, the colors.
    terminal.feed("\x1b]0;title\x07\x07\x1b]52;c;aGk=\x07\x1b[6n\x1b]11;?\x07ok");
    terminal.input(b"typed".to_vec());
    terminal.paste("pasted");
    terminal.stop();
    terminal.kill();
    assert_eq!(screen(&terminal.content()), ["ok"]);
    assert!(terminal.running_process().is_none());
    assert!(terminal.cwd().is_none());
    let mut seen = Vec::new();
    while let Some(Some(event)) = events.next().now_or_never() {
        seen.push(event);
    }
    assert_eq!(seen, [TerminalEvent::Wakeup]);
}

#[test]
fn an_unfinished_screen_update_is_shown_and_reset_empties_everything() {
    let (terminal, _events) = display(20);
    terminal.feed("\x1b[?2026hhalf");
    assert_eq!(screen(&terminal.content()), ["half"]);
    for line in 0..30 {
        terminal.feed(&format!("\nline {line}"));
    }
    assert!(terminal.content().history_size > 0);
    terminal.reset();
    let content = terminal.content();
    assert_eq!(content.history_size, 0);
    assert_eq!(screen(&content), [""; 0]);
    // The next text starts from the plain style and the first column.
    terminal.feed("\x1b[1;31mred");
    terminal.clear();
    terminal.feed("plain");
    let content = terminal.content();
    assert_eq!(screen(&content), ["plain"]);
    let (fresh, _events) = display(20);
    fresh.feed("plain");
    assert_eq!(content.cells[0].fg, fresh.content().cells[0].fg);
}

#[test]
fn a_narrower_screen_keeps_the_beginning_while_there_is_room() {
    let narrow = |rows| TermSize {
        columns: 10,
        rows,
        ..TermSize::default()
    };
    let (terminal, _events) = display(20);
    terminal.feed("panicked at one two\nleft\n");
    terminal.resize(narrow(6));
    let content = terminal.content();
    assert_eq!(screen(&content), ["panicked a", "t one two", "left"]);
    assert_eq!(content.history_size, 0);
    // What doesn't fit goes up, the end stays.
    terminal.resize(narrow(2));
    assert_eq!(screen(&terminal.content()), ["left"]);
    assert_eq!(terminal.content().history_size, 2);
}

#[test]
fn the_rows_of_a_text_are_counted_as_it_wraps() {
    let (terminal, _events) = display(10);
    assert_eq!(terminal.text_rows(), 1);
    // The first line takes two rows, the second fills its row to the last column.
    terminal.feed("panicked at one two\nexactly 10");
    assert_eq!(terminal.text_rows(), 3);
    // More than the screen has.
    terminal.feed(&"\nleft".repeat(20));
    assert_eq!(terminal.text_rows(), 23);
    terminal.resize(TermSize {
        columns: 10,
        rows: 2,
        ..TermSize::default()
    });
    assert_eq!(terminal.text_rows(), 23);
    terminal.reset();
    assert_eq!(terminal.text_rows(), 1);
}

#[test]
fn a_marked_place_opens_at_its_line() {
    let (terminal, _events) = display(40);
    terminal.feed(
        "panicked at \x1b]8;;file:///w/src/My%20lib.rs:12:5\x1b\\src/My lib.rs:12:5\x1b]8;;\x1b\\:\n",
    );
    let content = terminal.content();
    assert_eq!(screen(&content), ["panicked at src/My lib.rs:12:5:"]);
    let link = terminal.link_at(GridPoint::new(0, 14)).unwrap();
    let LinkTarget::Path { path, line, column } = link.target else {
        panic!("a path is expected");
    };
    assert!(path.ends_with("My lib.rs"), "{path}");
    assert_eq!((line, column), (Some(12), Some(5)));
    assert_eq!((link.start.column, link.end.column), (12, 29));
}
