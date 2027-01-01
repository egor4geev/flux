use std::path::Path;

use flux_dap::{Console, ConsoleLine, OutputKind};

use crate::debug::model::console_text::{Voice, Written};
use crate::i18n::tr;

const RESET: &str = "\x1b[0m";
const RED: &str = "\x1b[31m";
const BLUE: &str = "\x1b[34m";
const MUTED: &str = "\x1b[90m";

impl Voice {
    pub(crate) fn of(line: &ConsoleLine) -> Self {
        match line.kind {
            // A build that fails says why there, and not every one has colors of its own.
            OutputKind::Stdout | OutputKind::Build => Self::Program,
            OutputKind::Stderr => Self::Error,
            OutputKind::Console if line.place.is_some() => Self::Message,
            OutputKind::Important => Self::Message,
            OutputKind::Console => Self::Aside,
        }
    }

    fn color(self) -> &'static str {
        match self {
            Self::Program | Self::Answer | Self::Message => "",
            Self::Error | Self::Refusal => RED,
            Self::Question | Self::AgentQuestion => BLUE,
            Self::Aside => MUTED,
        }
    }
}

impl Written {
    /// The screen is empty; what was there isn't written once more.
    pub(crate) fn cleared(&mut self) {
        self.begun = false;
    }

    /// What there is in `console` and not on the screen. `voice` — who says a line, `own` — the
    /// core's own phrases in the user's language; the paths are written from `root` on.
    pub(crate) fn next(
        &mut self,
        console: &Console,
        root: &Path,
        voice: impl Fn(&ConsoleLine) -> Voice,
        own: impl Fn(&str) -> &str,
    ) -> String {
        let mut text = String::new();
        let lines = console.lines();
        let first = lines.front().map_or(0, |line| line.number);
        // The numbers go one by one: the place of the line is known without looking for it.
        let from = self.line.saturating_sub(first) as usize;
        for line in lines.iter().skip(from) {
            let old = line.number == self.line;
            let said = voice(line);
            // What the program and the build have printed is theirs to the letter.
            let of_core = line.kind == OutputKind::Important || said == Voice::Refusal;
            let fragment = match old {
                true => line.text.get(self.bytes..).unwrap_or_default(),
                false if of_core => own(&line.text),
                false => &line.text,
            };
            if !old {
                if self.begun {
                    text.push_str("\r\n");
                }
                self.begun = true;
                self.line = line.number;
            } else if fragment.is_empty() {
                continue;
            }
            // Of the line as it came: what is still to come continues that one.
            self.bytes = line.text.len();
            text.push_str(said.color());
            if said == Voice::AgentQuestion && !old {
                text.push_str(&format!("{} ", tr("agent")));
            }
            text.push_str(fragment);
            if said == Voice::Message && !old {
                text.push_str(&place(line, root));
            }
            // The program's own colors end with its line as well.
            if !said.color().is_empty() || fragment.contains('\x1b') {
                text.push_str(RESET);
            }
        }
        text
    }
}

/// ` web/orders.js:12`, which the screen makes a link.
fn place(line: &ConsoleLine, root: &Path) -> String {
    let Some(place) = &line.place else {
        return String::new();
    };
    let path = place.path.strip_prefix(root).unwrap_or(&place.path);
    format!("  {MUTED}{}:{}{RESET}", path.display(), place.line + 1)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_dap::{DebugEvent, DebugOutput, DebugState, Place};

    use super::*;

    fn say(state: &mut DebugState, kind: OutputKind, text: &str) {
        let place = (kind == OutputKind::Console).then(|| Place {
            path: PathBuf::from("/p/web/a.js"),
            line: 11,
            column: 0,
        });
        state.apply(vec![DebugEvent::Output(DebugOutput {
            kind,
            text: text.into(),
            place,
            children: None,
        })]);
    }

    fn next(written: &mut Written, state: &DebugState) -> String {
        written.next(state.console(), Path::new("/p"), Voice::of, |text| text)
    }

    /// As in a language that has other words for everything.
    fn abroad(written: &mut Written, state: &DebugState, voice: Voice) -> String {
        let voice = |line: &ConsoleLine| match line.kind {
            OutputKind::Important => Voice::Message,
            _ => voice,
        };
        written.next(state.console(), Path::new("/p"), voice, |_| "иначе")
    }

    #[test]
    fn only_the_phrases_of_the_core_are_translated() {
        for (kind, voice) in [
            (OutputKind::Stdout, Voice::Program),
            (OutputKind::Stderr, Voice::Error),
            (OutputKind::Build, Voice::Program),
            (OutputKind::Console, Voice::Message),
            (OutputKind::Console, Voice::Answer),
        ] {
            let (mut state, mut written) = (DebugState::default(), Written::default());
            say(&mut state, kind, "Error\n");
            let text = abroad(&mut written, &state, voice);
            assert!(text.contains("Error"), "{voice:?}: {text}");
            say(&mut state, OutputKind::Important, "Frame expired\n");
            assert_eq!(abroad(&mut written, &state, voice), "\r\nиначе");
        }
        let (mut state, mut written) = (DebugState::default(), Written::default());
        say(&mut state, OutputKind::Stderr, "Frame expired\n");
        assert_eq!(
            abroad(&mut written, &state, Voice::Refusal),
            format!("{RED}иначе{RESET}")
        );
    }

    #[test]
    fn a_line_in_two_pieces_comes_whole_in_any_language() {
        for (kind, voice) in [
            (OutputKind::Stderr, Voice::Error),
            (OutputKind::Important, Voice::Message),
        ] {
            let (mut state, mut written) = (DebugState::default(), Written::default());
            say(&mut state, kind, "Error");
            abroad(&mut written, &state, voice);
            say(&mut state, kind, " of the total\n");
            let rest = abroad(&mut written, &state, voice);
            assert!(rest.contains(" of the total"), "{voice:?}: {rest}");
        }
    }

    #[test]
    fn only_what_is_new_goes_to_the_screen() {
        let (mut state, mut written) = (DebugState::default(), Written::default());
        say(&mut state, OutputKind::Stdout, "one\ntw");
        assert_eq!(next(&mut written, &state), "one\r\ntw");
        assert_eq!(next(&mut written, &state), "");
        say(&mut state, OutputKind::Stdout, "o\nthree\n");
        assert_eq!(next(&mut written, &state), "o\r\nthree");
        written.cleared();
        state.clear_console();
        assert_eq!(next(&mut written, &state), "");
        say(&mut state, OutputKind::Stdout, "four\n");
        assert_eq!(next(&mut written, &state), "four");
    }

    #[test]
    fn what_the_agent_asks_has_its_sign() {
        let (mut state, mut written) = (DebugState::default(), Written::default());
        say(&mut state, OutputKind::Console, "> tokens.len()");
        let voice = |_: &ConsoleLine| Voice::AgentQuestion;
        let text = written.next(state.console(), Path::new("/p"), voice, |text| text);
        assert_eq!(text, format!("{BLUE}agent > tokens.len(){RESET}"));
    }

    #[test]
    fn errors_are_red_and_a_message_has_its_line() {
        let (mut state, mut written) = (DebugState::default(), Written::default());
        say(&mut state, OutputKind::Stderr, "bad\n");
        say(&mut state, OutputKind::Console, "sum=3\n");
        say(&mut state, OutputKind::Build, "Compiling");
        assert_eq!(
            next(&mut written, &state),
            format!("{RED}bad{RESET}\r\nsum=3  {MUTED}web/a.js:12{RESET}\r\nCompiling")
        );
    }

    #[test]
    fn the_colors_of_the_program_end_with_its_line() {
        let (mut state, mut written) = (DebugState::default(), Written::default());
        say(&mut state, OutputKind::Stdout, "\x1b[33mbest\nplain\n");
        assert_eq!(
            next(&mut written, &state),
            format!("\x1b[33mbest{RESET}\r\nplain")
        );
    }

    #[test]
    fn lines_that_are_gone_are_left_out() {
        let (mut state, mut written) = (DebugState::default(), Written::default());
        say(&mut state, OutputKind::Stdout, "first\n");
        next(&mut written, &state);
        for number in 0..10_050 {
            say(&mut state, OutputKind::Stdout, &format!("{number}\n"));
        }
        let text = next(&mut written, &state);
        assert!(text.starts_with("\r\n50\r\n51"), "{}", &text[..20]);
        assert!(text.ends_with("10049"));
    }
}
