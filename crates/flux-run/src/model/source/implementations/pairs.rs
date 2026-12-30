use crate::model::source::{Token, TokenKind};

/// Finds the end of every bracket. In a text that is being typed one that isn't closed ends with
/// what it stands in, and one that closes nothing is left out: the code around them is still read.
pub(in crate::model::source) fn pair(text: &str, tokens: &mut [Token]) {
    let last = tokens.len();
    let mut open: Vec<(u8, usize)> = Vec::new();
    // How many of `open` are of each kind.
    let mut counts = [0usize; 3];
    // How many were open at every `#if` around this place.
    let mut branches: Vec<usize> = Vec::new();
    for index in 0..last {
        let from = match tokens[index].kind {
            TokenKind::Sign(sign @ (b'(' | b'[' | b'{')) => {
                open.push((sign, index));
                counts[kind(sign)] += 1;
                continue;
            }
            TokenKind::Sign(sign @ (b')' | b']' | b'}')) if counts[kind(sign)] > 0 => open
                .iter()
                .rposition(|(opening, _)| kind(*opening) == kind(sign)),
            TokenKind::Directive => {
                let directive = &text[tokens[index].start + 1..tokens[index].end];
                let name = directive.trim_start();
                if name.starts_with("if") {
                    branches.push(open.len());
                } else if name.starts_with("endif") {
                    branches.pop();
                }
                // The other branch stands in the place of this one.
                match branches.last() {
                    Some(from) if name.starts_with("el") => Some(*from),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some(from) = from.filter(|from| *from < open.len()) else {
            continue;
        };
        for (sign, opening) in open.drain(from..) {
            counts[kind(sign)] -= 1;
            tokens[opening].close = index;
        }
    }
    for (_, opening) in open {
        tokens[opening].close = last;
    }
}

fn kind(sign: u8) -> usize {
    match sign {
        b'(' | b')' => 0,
        b'[' | b']' => 1,
        _ => 2,
    }
}
