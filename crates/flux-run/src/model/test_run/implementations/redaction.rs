//! What must not leave with a failed test: passwords, keys and the values given to the run. The
//! rest of the output is what the agent works from, so code, counts and paths stay.

use crate::model::parsing::clean;
use crate::model::test_run::OpenBrackets;

const MASK: &str = "•••";

/// How the keys of known services begin.
const KEYS: &[&str] = &[
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxs-",
    "AKIA",
    "ASIA",
    "AIza",
    "eyJ",
    "SG.",
    "hooks.slack.com/services/",
];

/// Variables have such names too; a key goes on without `_` and is at least [`ONE_WORD_LENGTH`]
/// long.
const ONE_WORD_KEYS: &[&str] = &["npm_", "hf_"];

const ONE_WORD_LENGTH: usize = 30;

/// What follows the beginning of a key is at least this long, and no plain words with dashes.
const KEY_LENGTH: usize = 12;

/// Words don't get this long without a space.
const WORDS_LENGTH: usize = 40;

/// Fields with such a name hold a secret, whatever it looks like: `api_key`, `API-KEY` and `apiKey`
/// are one name. A `token` may also be one of a lexer or of a language model.
const SECRET_NAMES: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "pwd",
    "credential",
    "secretkey",
    "apikey",
    "privatekey",
    "accesskey",
    "accountkey",
    "authkey",
    "accesstoken",
    "apitoken",
    "authtoken",
    "bearertoken",
    "refreshtoken",
    "sessiontoken",
];

/// Between a name and its value; the longer ones first.
const OPERATORS: &[&str] = &["===", "!==", "=>", "==", "!=", ":=", "=", ":"];

const COMPARED: &[&str] = &["===", "!==", "==", "!="];

/// Values that are no secret under any name.
const PLAIN: &[&str] = &[
    "none",
    "null",
    "nil",
    "undefined",
    "true",
    "false",
    "\"\"",
    "''",
    // `credentials` of a browser's request.
    "\"include\"",
    "\"omit\"",
    "\"same-origin\"",
    "'include'",
    "'omit'",
    "'same-origin'",
];

/// Names with one of these hold a number.
const COUNTS: &[&str] = &["tokens", "count", "len", "size", "limit", "attempt"];

const TYPES: &[&str] = &[
    "str", "string", "String", "char", "bytes", "bool", "boolean", "int", "float", "number", "any",
    "unknown", "usize", "u8", "u32", "u64", "i32", "i64", "f32", "f64", "Option", "Optional",
    "Vec", "None",
];

/// `text` without its secrets, before anything is cut out of it. None of a private key stays.
pub(super) fn redact(text: &str, secrets: &[String]) -> String {
    let mut text = clean(text, false);
    // First, as a whole: the rules below would take a value with spaces apart.
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        text = text.replace(secret, MASK);
    }
    let mut out = String::with_capacity(text.len());
    let (mut key, mut open) = (false, OpenBrackets::default());
    for line in text.split_inclusive('\n') {
        key |= line.contains("-----BEGIN ") && line.contains("PRIVATE KEY-----");
        if key || open.depth > 0 && !open.soft && is_dump(line) {
            out.push_str(MASK);
            if line.ends_with('\n') {
                out.push('\n');
            }
            key &= !(line.contains("-----END ") && line.contains("PRIVATE KEY-----"));
        } else {
            // Brackets left open by a slip don't take the whole output with them.
            if line.trim().is_empty() {
                open = OpenBrackets::default();
            }
            open = redact_line(line, open, &mut out);
        }
    }
    out
}

/// Whether the value of the variable `name` is hidden wherever it comes up. Switches, plain words
/// and folders are not: they are in every trace.
pub(super) fn is_secret(name: &str, value: &str) -> bool {
    let value = value.trim();
    let name = name.to_ascii_lowercase();
    let part = |parts: &[&str]| name.split(['_', '-']).any(|part| parts.contains(&part));
    let switch = ["", "0", "1", "true", "false", "yes", "no", "on", "off"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word));
    if switch {
        return false;
    }
    if is_secret_name(&name) || has_word(&name, "token") || part(&["pass"]) {
        return true;
    }
    let word = value.chars().all(char::is_alphabetic) && !part(&["key", "auth", "cookie"]);
    let folder = !value.contains("://")
        && value.contains(['/', '\\'])
        && !value.split(['/', '\\']).any(is_random);
    !word && !folder && value.chars().count() >= 8
}

fn is_secret_name(name: &str) -> bool {
    let joined = joined(name);
    is_header(name)
        || has_word(name, "secret")
        || SECRET_NAMES.iter().any(|secret| joined.contains(secret))
}

/// `API_KEY`, `api-key` and `apiKey` as one word.
fn joined(name: &str) -> String {
    let letters = name.chars().filter(|c| !matches!(c, '_' | '-'));
    letters.map(|c| c.to_ascii_lowercase()).collect()
}

/// Whether `word` is one of the words in `name`, or their plural: `userToken`, `TOKENS`, but no
/// `tokenizer`.
fn has_word(name: &str, word: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.match_indices(word).any(|(at, _)| {
        let end = at + word.len();
        let plural = lower[end..].starts_with('s') as usize;
        let goes_on = |end: usize| {
            let (before, after) = name.split_at(end);
            let (last, next) = (before.chars().next_back(), after.chars().next());
            next.is_some_and(|next| next.is_ascii_alphabetic())
                && !(last.is_some_and(|last| last.is_ascii_lowercase())
                    && next.is_some_and(|next| next.is_ascii_uppercase()))
        };
        !goes_on(end) || !goes_on(end + plural)
    })
}

/// Whether `text` is long and mixed enough for a key of a service.
fn is_random(text: &str) -> bool {
    text.len() >= WORDS_LENGTH
        || text.len() >= KEY_LENGTH && text.contains(|c: char| c.is_ascii_digit())
}

/// Headers whose value has several words.
fn is_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with("authorization") || name.ends_with("cookie")
}

/// The whole value of a header, up to the quote that opened before it.
fn header_value<'a>(before: &str, value: &'a str) -> &'a str {
    let quote = before.chars().next_back().filter(|c| "\"'`".contains(*c));
    let end = value.find(|c| matches!(c, '\r' | '\n') || Some(c) == quote);
    &value[..end.unwrap_or(value.len())]
}

fn is_field_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
}

/// The name of the field that `text` starts with.
fn field_name(text: &str) -> &str {
    &text[..text.find(|c| !is_field_char(c)).unwrap_or(text.len())]
}

/// Adds `line` to `out` without its secrets. `open` brackets of a secret value are still open from
/// the line before: the strings in them are hidden, the rest is what the value is wrapped in.
/// Returns those open at the end of this one.
fn redact_line(line: &str, mut open: OpenBrackets, out: &mut String) -> OpenBrackets {
    // Before `shown` there is a string that stays: its quotes and brackets mean nothing.
    let (mut at, mut shown) = (0, 0);
    while let Some(c) = line[at..].chars().next() {
        let (before, rest) = line.split_at(at);
        if open.depth > 0 && at >= shown {
            let bytes = || bytes_end(before, rest).filter(|_| !open.soft);
            match string_end(rest).or_else(bytes) {
                Some(end) if open.soft && !is_key(&rest[..end]) => shown = at + end,
                Some(end) => {
                    out.push_str(MASK);
                    at += end;
                    continue;
                }
                None => {}
            }
        }
        let starts = !before.ends_with(is_field_char);
        let login = || Some((3, 3 + login_end(rest.strip_prefix("://")?)?));
        let hidden = starts
            .then(|| field_value(before, rest).or_else(|| key_range(rest)))
            .flatten()
            .or_else(login);
        if let Some((start, end)) = hidden {
            out.push_str(&rest[..start]);
            at += end;
            if start < end {
                out.push_str(MASK);
                continue;
            }
            // The brackets of a secret value open here.
            open.soft = (open.soft || open.depth == 0) && !is_secret_name(field_name(rest));
            open.depth += 1;
            out.push_str(&line[at..at + 1]);
            at += 1;
            continue;
        }
        match c {
            _ if at < shown => {}
            '(' | '[' | '{' if open.depth > 0 => open.depth += 1,
            ')' | ']' | '}' => open.depth = open.depth.saturating_sub(1),
            _ => {}
        }
        out.push(c);
        at += c.len_utf8();
    }
    open
}

/// Whether the string `text` could be a key, not a word or a phrase.
fn is_key(text: &str) -> bool {
    let inner = text.trim_matches(|c| "\\\"'`".contains(c));
    is_random(inner) && !inner.contains(char::is_whitespace)
}

/// The end of the bytes that `rest` starts with: `[104, 117]`, `[]uint8{0x68, 0x75}`.
fn bytes_end(before: &str, rest: &str) -> Option<usize> {
    if !before.ends_with(['[', '{']) {
        return None;
    }
    let part = |c: char| c.is_ascii_hexdigit() || matches!(c, 'x' | ',' | ' ');
    let end = rest.find(|c| !part(c))?;
    let listed = rest[..end].contains(',') && rest[end..].starts_with([']', '}']);
    listed.then_some(end)
}

/// Bytes with their text: `00000000  68 75 6e  |hun|`.
fn is_dump(line: &str) -> bool {
    line.contains("  |") && line.trim_end().ends_with('|')
}

/// The secret of the field that `rest` starts with (`password=…`, `"apiKey": "…"`, `--token …`):
/// where it begins and ends. An empty one: brackets open there, and the strings in them are it.
fn field_value(before: &str, rest: &str) -> Option<(usize, usize)> {
    let name = field_name(rest);
    let secret = is_secret_name(name);
    if !secret && !has_word(name, "token") {
        return None;
    }
    let tail = &rest[name.len()..];
    let (value, operator) = after_name(before, name, tail)?;
    let start = rest.len() - value.len();
    // `unexpected token: ident`, said by a compiler.
    let after_word = before.ends_with(' ') && {
        let word = before.trim_end().chars().next_back();
        word.is_some_and(char::is_alphabetic)
    };
    let said = !secret && operator == ":" && tail.starts_with(": ") && after_word;
    if let Some(end) = string_end(value) {
        // `{ token: '=>' }` of a lexer; no real one is this short.
        let stays = PLAIN.contains(&&value[..end])
            || !secret && end <= 5
            || said && !is_random(&value[..end]);
        return (!stays).then_some((start, start + end));
    }
    if let Some(end) = bare_list(value).filter(|_| secret) {
        return Some((start + 1, start + end));
    }
    if let Some(bracket) = bracket(value, COMPARED.contains(&operator)) {
        return Some((start + bracket, start + bracket));
    }
    let word = if is_header(name) && operator == ":" {
        header_value(before, value)
    } else if operator == ">" {
        value.split(['<', '\r', '\n']).next().unwrap_or_default()
    } else {
        let end = value.find(|c: char| c.is_whitespace() || ",;\"'`".contains(c));
        value[..end.unwrap_or(value.len())].trim_end_matches([')', ']', '}', ':', '|'])
    };
    let stays = word.is_empty()
        || word.starts_with(MASK)
        || said && !is_random(word)
        || is_code(name, word)
        || is_number_of(name, secret, word)
        || operator == ":" && is_type(word, secret);
    (!stays).then_some((start, start + word.len()))
}

/// The value after the field `name`, and what ties them. `tail` is what follows the name.
fn after_name<'a>(before: &str, name: &str, tail: &'a str) -> Option<(&'a str, &'static str)> {
    let quotes = ['\\', '\'', '"', '`'];
    let after = tail.trim_start_matches(quotes);
    // `config["password"] = …`, `password[16] = …`
    let index = after
        .starts_with([']', '['])
        .then(|| after.find(']'))
        .flatten();
    let after = after[index.map_or(0, |end| end + 1)..].trim_start_matches([' ', '\t']);
    let operator = OPERATORS.iter().find(|it| after.starts_with(**it));
    let (value, operator) = if after.starts_with("::") {
        return None;
    } else if let Some(operator) = operator {
        let value = &after[operator.len()..];
        match type_end(value).filter(|_| *operator == ":") {
            Some(at) => (&value[at..], "="),
            None if *operator == ":" => (after_types(value), ":"),
            None => (value, *operator),
        }
    } else if name.starts_with("--") && tail.starts_with([' ', '\t']) {
        (tail, " ")
    } else if before.ends_with('<') {
        // `<password>…</password>`
        (tail.strip_prefix('>').filter(|it| it.contains("</"))?, ">")
    } else {
        // `setenv("PASSWORD", "…")`, `env.PASSWORD || "…"`
        let argument = tail.starts_with(quotes) && before.trim_end_matches(quotes).ends_with('(');
        let value = match argument {
            true => after.strip_prefix(','),
            false => after
                .strip_prefix("||")
                .or_else(|| after.strip_prefix("??")),
        };
        let value = value?.trim_start_matches([' ', '\t']);
        string_end(value)?;
        (value, ",")
    };
    let value = value.trim_start_matches([' ', '\t']);
    // `Authorization: Basic …`: the scheme stays.
    let payload = after_scheme(value, "bearer").or_else(|| after_scheme(value, "basic"));
    Some((payload.unwrap_or(value), operator))
}

/// Where the value begins after the type in `password: String = "…"`.
fn type_end(value: &str) -> Option<usize> {
    let head = &value[..value.floor_char_boundary(80)];
    let named = |c: char| c.is_ascii_alphanumeric() || " _:&'<>[]|.?".contains(c);
    let at = head.find(" = ")?;
    head[..at].chars().all(named).then_some(at + 3)
}

/// `value` after the types that a dump in Go puts before it: `(string) (len=7) "…"`.
fn after_types(value: &str) -> &str {
    let mut value = value.trim_start_matches([' ', '\t']);
    while let Some((group, next)) = value.strip_prefix('(').and_then(|it| it.split_once(')')) {
        let next = next.trim_start_matches(' ');
        if group.contains(['(', '"']) || !next.starts_with(['(', '[', '{', '"']) {
            break;
        }
        value = next;
    }
    value
}

/// What comes after the scheme `name` of an authorization.
fn after_scheme<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let head = text.get(..name.len())?;
    let tail = &text[name.len()..];
    let named = head.eq_ignore_ascii_case(name) && tail.starts_with([' ', '\t']);
    named.then(|| tail.trim_start_matches([' ', '\t']))
}

/// Where brackets open in a value like `Some(…)`, `new Secret(…)`, `Secret { … }`, `[…]`,
/// `[]string{…}`. After a comparison, `expected {` is where the code goes on.
fn bracket(value: &str, compared: bool) -> Option<usize> {
    let words = ["&mut ", "new ", "await "];
    let called = words.iter().find_map(|word| value.strip_prefix(word));
    let part = |c: char| c.is_ascii_alphanumeric() || "_.:&!<>*".contains(c);
    let mut tail = called.unwrap_or(value).trim_start_matches(part);
    // `[]string`, `map[string]string`: a type goes on after its brackets.
    while let Some((group, next)) = tail.strip_prefix('[').and_then(|it| it.split_once(']')) {
        let named = |c: char| c.is_ascii_alphabetic() || c == '*' || c == '[';
        if group.contains(['"', '\'', '`']) || !next.starts_with(named) {
            break;
        }
        tail = next.trim_start_matches(part);
    }
    let tail = tail
        .strip_prefix(' ')
        .filter(|it| it.starts_with('{') && !compared)
        .unwrap_or(tail);
    is_wrapper(tail).then_some(value.len() - tail.len())
}

/// Where the words of a list end that Go prints without quotes: `[Basic dXNlcg==]`.
fn bare_list(value: &str) -> Option<usize> {
    let list = value.strip_prefix('[')?;
    let end = list.find(|c| "[](){}\"'`,\r\n".contains(c))?;
    (end > 0 && list[end..].starts_with(']')).then_some(end + 1)
}

/// Whether `text` starts with the brackets of a call or of a structure, not with those in a
/// password like `x1(y[z`.
fn is_wrapper(text: &str) -> bool {
    let (mut closing, mut last) = (Vec::new(), ' ');
    for (at, c) in text.char_indices().take(200) {
        match c {
            '(' => closing.push(')'),
            '[' => closing.push(']'),
            '{' => closing.push('}'),
            _ if closing.is_empty() => return false,
            ')' | ']' | '}' if closing.pop() != Some(c) => return false,
            ')' | ']' | '}' if closing.is_empty() => {
                return !text[at + 1..].starts_with(char::is_alphanumeric);
            }
            '"' | '\'' | '`' => return true,
            // `Some(` at the end of a line, `Secret { … }`
            _ if c.is_whitespace() && "([{".contains(last) => return true,
            // `derive(salt,` with the rest on the next line
            '\r' | '\n' if last == ',' => return true,
            ' ' if text[at + 1..].starts_with('{') => return true,
            _ => {}
        }
        last = c;
    }
    false
}

/// The program's own names, a folder or nothing at all: no secret itself.
fn is_code(name: &str, word: &str) -> bool {
    let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '?' | '!');
    let own = ["self.", "this."].iter().any(|own| word.starts_with(own)) || word.contains("::");
    let folder = name.to_ascii_lowercase().ends_with("pwd") && word.starts_with(['/', '~']);
    let plain = PLAIN.iter().any(|plain| word.eq_ignore_ascii_case(plain));
    // `login(user, password=password)`, `api_key: ApiKey`
    let same = joined(word) == joined(name);
    folder || plain || same || matches!(word, "if" | "match") || own && word.chars().all(named)
}

/// `max_tokens: 4096`, `token == 5`: how many, not a code of a few digits.
fn is_number_of(name: &str, secret: bool, word: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let counted = COUNTS.iter().any(|count| name.contains(count));
    let number = word
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '_' | '.'));
    number && (counted || !secret && word.len() < 6)
}

/// `&str`, `Option<String>`; for a lexer's token `TokenKind` too.
fn is_type(word: &str, secret: bool) -> bool {
    word.split(['<', '>']).all(|part| {
        let part = part.trim_start_matches('&');
        let own = !secret
            && part.starts_with(|c: char| c.is_ascii_uppercase())
            && part.contains(|c: char| c.is_ascii_lowercase())
            && part.chars().all(|c| c.is_ascii_alphabetic());
        part.is_empty() || own || TYPES.contains(&part)
    })
}

/// The end of the string that `text` starts with, if it does: `"…"`, `b"…"`, or `\"…\"` inside
/// another one. A string without an end takes the line.
fn string_end(text: &str) -> Option<usize> {
    // Each asked for a few letters only: a long line is asked at every place of it.
    let leading = |text: &str, most: usize, of: &str| {
        let letters = text.chars().take(most);
        letters.take_while(|c| of.contains(*c)).count()
    };
    let quoted = &text[leading(text, 4, "bBfFrRuU#@$&")..];
    let inner = &quoted[leading(quoted, 16, "\\")..];
    let quote = inner
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let depth = quoted.len() - inner.len();
    let start = text.len() - inner.len() + 1;
    let line = text.trim_end_matches(['\r', '\n']).len();
    let long = quote.to_string().repeat(3);
    if inner.starts_with(&long) {
        let end = text[start + 2..].find(&long).map(|at| start + 2 + at + 3);
        return Some(end.unwrap_or(line));
    }
    let mut slashes = 0;
    for (at, c) in text[start..].char_indices() {
        let closes = slashes <= depth || depth == 0 && slashes % 2 == 0;
        if c == quote && closes {
            return Some(start + at + 1);
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
    }
    Some(line)
}

/// A key of a service, or the token after `Bearer`, that `rest` starts with: where it begins and
/// ends.
fn key_range(rest: &str) -> Option<(usize, usize)> {
    let end = |text: &str| {
        text.find(|c| !(is_field_char(c) || matches!(c, '.' | '/' | '+' | '=' | '~')))
            .unwrap_or(text.len())
    };
    if let Some(token) = after_scheme(rest, "bearer") {
        let start = rest.len() - token.len();
        return is_random(&token[..end(token)]).then_some((start, start + end(token)));
    }
    let starts = |prefixes: &[&'static str]| {
        let prefix = prefixes.iter().find(|prefix| rest.starts_with(**prefix));
        prefix.map(|prefix| (*prefix, &rest[prefix.len()..]))
    };
    if let Some((prefix, key)) = starts(ONE_WORD_KEYS) {
        let key = field_name(key);
        let one = key.len() >= ONE_WORD_LENGTH && !key.contains(['_', '-']);
        return one.then_some((0, prefix.len() + key.len()));
    }
    let (prefix, key) = starts(KEYS)?;
    let part = |c| is_field_char(c) || c == '.' || c == '/' && prefix.ends_with('/');
    let end = key.find(|c| !part(c)).unwrap_or(key.len());
    is_random(&key[..end]).then_some((0, prefix.len() + end))
}

/// Where the user and the password of an address end, after its `://`.
fn login_end(address: &str) -> Option<usize> {
    address.split(['/', ' ', '\n', '\t']).next()?.rfind('@')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not one of these is a key anyone gave out.
    const FAKE: &str = "sample0sample0sample0";

    /// Hides everything that says `sample`, and says so.
    fn hides(text: &str) {
        let out = redact(text, &[]);
        assert!(
            !out.contains("sample") && out.contains(MASK),
            "{text} → {out}"
        );
    }

    #[test]
    fn a_field_with_a_telling_name_loses_its_value() {
        for text in [
            "AWS_SECRET_ACCESS_KEY=sample",
            "aws_secret_access_key = sample",
            "SECRET_KEY=sample",
            "PRIVATE_KEY=sample",
            "token_value=sample",
            "passwordHash=sample",
            "apiKey: sample",
            "userTokens=sample",
            "ACCESS_TOKEN=sample",
            "clientSecret: 'sample'",
            "\"apiKey\": \"sample\"",
            "password => sample",
            "password=my.sample",
            "password=k8(sample[Q",
            "password=k8(sample[Q\n",
            "connect(password=k8(sample[Q, user=bob)\n",
            "password: sample(4)x",
            "password: correct.sample",
            "secret: 12sample",
            "pwd=sample;Database=x",
            "passphrase: sample",
            "assert token == 'sample'",
            "token !== \"sample\"",
            "token := \"sample\"",
            "Authorization: Basic sample",
            "authorization: 'bearer sample'",
            "Authorization: Bearer sample",
            "password=sample",
            "--token sample",
            "--token 'a sample phrase'",
            "TOKEN='sample phrase'",
            "password=b\"sample\"",
            "password := `a sample`",
            "let password: String = \"sample\".into();",
            "password: str = \"sample\"",
            "const token: string = 'sample';",
            "config[\"password\"] = \"sample\"",
            "setenv(\"DB_PASSWORD\", \"sample\")",
            ".header(\"X-Auth-Token\", 'sample')",
            "  token: sample",
            "Config(user=bob, password=sample)",
            "char password[16] = \"sample\";",
            "env.PASSWORD || 'sample'",
            "<password>a sample</password>",
            "password = \"\"\"sample\"\"\"",
            "password: &\"sample\"",
            "{User:bob Token:sample Port:1}",
            "X-Auth-Key: sample",
            "AccountName=me;AccountKey=sample==;Suffix=x",
            "Set-Cookie: sid=sample; Path=/sample",
            "-H 'Authorization: Digest username=\"sample\", response=sample'",
        ] {
            hides(text);
        }
        assert_eq!(
            redact("Authorization: Basic sample", &[]),
            "Authorization: Basic •••"
        );
        assert_eq!(redact("a=1 password=x, b=2", &[]), "a=1 password=•••, b=2");
        assert_eq!(redact("f(password=x) == 1", &[]), "f(password=•••) == 1");
        let text = redact("-H 'Authorization: token x y' -v", &[]);
        assert_eq!(text, "-H 'Authorization: •••' -v");
    }

    #[test]
    fn a_wrapped_or_escaped_value_is_hidden() {
        for text in [
            "Config { password: Some(\"sample\") }",
            "api_key: Secret(\"sample\")",
            "password = String::from(\"sample\")",
            "auth_token = new Secret('sample')",
            "password: SecretStr('sample')",
            "password = sha256(\"sample\")",
            "api_keys: [\"sample\", \"sample\"]",
            "secret: Secret { value: \"sample\" }",
            "\"{\\\"password\\\":\\\"sample\\\"}\"",
            "{\"password\": \"a\\\"sample\"}",
            "\"{\\\"password\\\":\\\"a\\\\\\\"sample\\\"}\"",
            "Config {\n    password: Some(\n        \"sample\",\n    ),\n}",
            "password = derive(salt,\n    \"sample\")",
            "password = derive(salt,\r\n    b\"sample\")\r\n",
        ] {
            hides(text);
        }
        let text = redact("Config { password: Some(\"x\"), user: \"bob\" }", &[]);
        assert_eq!(text, "Config { password: Some(•••), user: \"bob\" }");
        let text = redact("password: Some(\n  \"x\",\n),\nuser: \"bob\"", &[]);
        assert_eq!(text, "password: Some(\n  •••,\n),\nuser: \"bob\"");
        let text = redact("{\"password\": \"a\\\"b\", \"user\": \"bob\"}", &[]);
        assert_eq!(text, "{\"password\": •••, \"user\": \"bob\"}");
        let key = format!("secret: Url {{ at: ghp_{FAKE}, to: https://me:sample@host }}, \"a\"");
        assert_eq!(
            redact(&key, &[]),
            "secret: Url { at: •••, to: https://•••@host }, \"a\""
        );
        let text = redact(&format!("token: Some(\n  \"{FAKE}\",\n  \"a (b\",\n)"), &[]);
        assert_eq!(text, "token: Some(\n  •••,\n  \"a (b\",\n)");
        // Brackets that never close hide strings only up to an empty line.
        let text = redact("password: Some(\n\nleft: \"a\"", &[]);
        assert_eq!(text, "password: Some(\n\nleft: \"a\"");
    }

    /// As `testify` prints two structures that differ.
    #[test]
    fn a_dump_in_go_loses_its_secrets() {
        for (dumped, stays) in [
            (
                "  (string) (len=8) \"password\": (string) (len=7) \"sample0\"",
                "  (string) (len=8) \"password\": (string) (len=7) •••",
            ),
            (
                "  APIKey: (*string)((len=9) \"a sample0\"),\n- Retry: (int) 1",
                "  APIKey: (*string)((len=9) •••),\n- Retry: (int) 1",
            ),
            (
                " Token: (string) (len=6) \"sample\",\n Name: (string) (len=3) \"bob\"",
                " Token: (string) (len=6) •••,\n Name: (string) (len=3) \"bob\"",
            ),
            (
                " Password: ([]uint8) (len=2) {\n  00000000  68 75    |hu|\n },\n Name: \"bob\"",
                " Password: ([]uint8) (len=2) {\n•••\n },\n Name: \"bob\"",
            ),
            (
                "{Password:[]uint8{0x68, 0x75}, Sizes:[]int{1, 2}}",
                "{Password:[]uint8{•••}, Sizes:[]int{1, 2}}",
            ),
            (
                "map[Authorization:[Basic sample0] Accept:[text/html]]",
                "map[Authorization:[•••] Accept:[text/html]]",
            ),
            (
                "{Password:[104 117] Sizes:[1 2]}",
                "{Password:[•••] Sizes:[1 2]}",
            ),
            (
                "{Secrets:map[string]string{\"a\":\"sample\"}, Name:\"bob\"}",
                "{Secrets:map[string]string{•••:•••}, Name:\"bob\"}",
            ),
        ] {
            assert_eq!(redact(dumped, &[]), stays);
        }
    }

    #[test]
    fn keys_and_logins_are_hidden_anywhere() {
        for prefix in KEYS {
            let text = redact(&format!("got {prefix}{FAKE} from it"), &[]);
            assert_eq!(text, format!("got {MASK} from it"));
        }
        for prefix in ONE_WORD_KEYS {
            let text = redact(&format!("got {prefix}{FAKE}{FAKE} from it"), &[]);
            assert_eq!(text, format!("got {MASK} from it"));
        }
        let text = redact("https://hooks.slack.com/services/T0/B0/sample0sample", &[]);
        assert_eq!(text, "https://•••");
        let text = redact(&format!("curl -H 'Bearer {FAKE}' it"), &[]);
        assert_eq!(text, format!("curl -H 'Bearer {MASK}' it"));
        hides("postgres://user:sample@host/db");
        hides("-----BEGIN RSA PRIVATE KEY-----\nsample\n-----END RSA PRIVATE KEY-----");
        let text = redact(
            "-----BEGIN PRIVATE KEY-----\nx\n-----END PRIVATE KEY-----\nnext",
            &[],
        );
        assert_eq!(text, "•••\n•••\n•••\nnext");
    }

    #[test]
    fn values_of_the_run_are_hidden_whole() {
        let text = redact(
            "password=a long sample, a long sample.",
            &["a long sample".into()],
        );
        assert_eq!(text, "password=•••, •••.");
    }

    #[test]
    fn names_words_and_code_stay() {
        for text in [
            "at src/task-list.test.ts:4:50",
            "disk-cache-of-2024-reports is stale",
            "handles basic usage",
            "Basic math > adds 2 numbers",
            "a bearer token is required",
            "TZ=Asia/Tokyo",
            "assert malaysia == asiatic",
            "let token = lexer.next_token();",
            "let token: Token = lexer.next_token();",
            "token: Token::Number,",
            "secret = self.secret",
            "password: None, token: null",
            "password=\"\"",
            "assert token_count == 5",
            "max_tokens: 200000,",
            "if token == None {",
            "fn parse(token: &str) -> bool",
            "let known = |token: &str| words.contains(token);",
            "tokens == [\"let\", \"x\"]",
            "token: Token { kind: \"let\" }",
            "{ token: 'let' } == { token: '=>' }",
            "PWD=/Users/me/project",
            "error: unexpected token: `}`",
            "unexpected token: ident at 5",
            "min_password_length == 8",
            "secret_len == 32",
            "tokenizer: 'cl100k', secretary: \"Bob\"",
            "fn login(user: &str, password: &str) -> bool",
            "struct Config { password: Option<String>, token: String }",
            "let token = match self.peek() {",
            "credentials: \"include\"",
            "[\"email\", \"password\", \"name\"]",
            "token: Option<Token>,",
            "token: Ident(\"function\"), tokens: [Punct(\"(\"), Ident(\"x\")]",
            "token=Token(kind=\"identifier\", value=\"x\")",
            "tokens: [101, 2023, 102]",
            "Client(user=user, password=password, api_key: ApiKey)",
            "npm_config_user_agent_of_node_22 = hf_tokenizer_from_pretrained_v2",
            "expected tokens, got none",
        ] {
            assert_eq!(redact(text, &[]), text);
        }
        let code = "if password != expected {\n    t.Fatalf(\"got %q\", password)\n}";
        assert_eq!(redact(code, &[]), code.replace("expected", MASK));
    }

    #[test]
    fn switches_words_and_folders_of_the_environment_stay() {
        for (name, value) in [
            ("CI", "1"),
            ("NODE_ENV", "test"),
            ("NODE_ENV", "development"),
            ("TOKENIZERS_PARALLELISM", "false"),
            ("PYTHONPATH", "src/backend/lib"),
            ("PYTHONPATH", "/Users/me/Projects/lib"),
        ] {
            assert!(!is_secret(name, value), "{name}");
        }
        for (name, value) in [
            ("MY_TOKEN", "xyz"),
            ("DB_PASS", "hunter"),
            ("SIGNING_KEY", "abcdefghijkl"),
            ("TOKEN_FILE", "/run/secrets/key"),
            ("DB", "postgres://user:sample@host/db"),
            ("OTHER", "long-value"),
            ("OTHER", "K7MDENG1K7MDENG/bPxRfi"),
        ] {
            assert!(is_secret(name, value), "{name}");
        }
    }
}
