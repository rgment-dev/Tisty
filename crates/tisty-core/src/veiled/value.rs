//! Whether what stands beside a name is a secret or something that only stands where one would.

use super::HIDDEN;

const JUDGED: usize = 256;
const LONGEST_WORD: usize = 64;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Mixes {
    pub upper: bool,
    pub lower: bool,
    pub digit: bool,
    pub other: bool,
    pub space: bool,
}

impl Mixes {
    pub fn all(self) -> bool {
        self.upper && self.lower && self.digit
    }

    fn letter(self) -> bool {
        self.upper || self.lower
    }
}

pub(super) fn mixes(value: &str) -> Mixes {
    let mut said = Mixes::default();
    for one in value.chars().take(JUDGED) {
        match one {
            one if one.is_uppercase() => said.upper = true,
            one if one.is_alphabetic() => said.lower = true,
            one if one.is_ascii_digit() => said.digit = true,
            one if one.is_whitespace() => said.space = true,
            '_' | '-' | '.' | ':' | '/' | HIDDEN => {}
            _ => said.other = true,
        }
    }
    said
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Name {
    /// It opens something with words a person chose, short ones too.
    Password,
    /// It names a secret and nothing else.
    Secret,
    /// It may name one: a key of a table, a token of a text.
    Perhaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Written {
    /// NAME=one, as a shell or a file of settings has it.
    Setting,
    Quoted,
    /// All that is left of a line its name opens.
    Line,
    /// Anywhere else, code among it.
    Loose,
}

pub(super) fn is_secret(value: &str, name: Name, written: Written) -> bool {
    let near = &value[..value.floor_char_boundary(JUDGED)];
    if near.contains("://") || stands_for_another(value) {
        return false;
    }
    let open = matches!(written, Written::Line | Written::Loose);
    if (open && value.starts_with(['(', '|'])) || (written != Written::Quoted && is_code(value)) {
        return false;
    }
    let long = value.chars().take(JUDGED).count();
    let said = mixes(value);
    if said.space {
        return !open
            && match name {
                Name::Password => a_phrase(value),
                Name::Secret => long >= 32 && said.all() && said.other && !a_sentence(value),
                Name::Perhaps => false,
            };
    }
    let both = said.digit && said.letter();
    match name {
        Name::Perhaps => {
            (long >= 24 && dense(value))
                || (matches!(written, Written::Setting | Written::Line) && long >= 8 && said.all())
        }
        Name::Secret => match open {
            true => long >= 8 && both && !names_a_thing(value),
            false => long >= 8 && (both || (long >= 16 && blended(value) && !names_a_thing(value))),
        },
        Name::Password => match written {
            Written::Setting => long >= 4,
            Written::Quoted => {
                let bare = value.trim_end_matches([':', '…', '*', '.', '?', '!']);
                let said = mixes(bare);
                (long >= 4 && (said.digit || (said.other && said.letter())))
                    || (long >= 8 && (blended(bare) || one_word(bare)) && !names_a_thing(bare))
            }
            Written::Line | Written::Loose => {
                let mixed = (long >= 6 && both) || (long >= 8 && said.other && said.letter());
                let numbers = said.digit && !said.letter() && !said.other;
                let few = if written == Written::Line { 4 } else { 6 };
                let alone = written == Written::Line && long >= 8 && one_word(value);
                ((mixed || alone) && !names_a_thing(value)) || (numbers && long >= few)
            }
        },
    }
}

/// A file, a version or another name: what a line of its own may say under a few words that end in password.
pub(super) fn names_something_else(value: &str) -> bool {
    let version = value.trim_start_matches(['v', 'V']);
    (value.contains(['/', '\\']) && value.contains('.'))
        || value.ends_with(':')
        || (version.contains('.')
            && version.split(['.', '-']).all(|one| {
                !one.is_empty() && one.len() <= 4 && one.bytes().all(|one| one.is_ascii_digit())
            }))
}

/// What stands where only a secret does, whatever it looks like, but a gap for one.
pub(super) fn was_chosen(value: &str) -> bool {
    value.len() >= 4 && !stands_for_another(value) && !value.starts_with('-')
}

/// 2026-12-30, alone: the entry of a day and seldom a password.
pub(super) fn is_a_day(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    let long: Vec<usize> = parts.iter().map(|one| one.len()).collect();
    long == [4, 2, 2]
        && parts
            .iter()
            .all(|one| one.bytes().all(|one| one.is_ascii_digit()))
}

/// RUST_LOG=debug: it says its own name, and is judged by it.
pub(super) fn is_a_setting(value: &str) -> bool {
    value.split_once('=').is_some_and(|(name, said)| {
        name.len() >= 3
            && name.contains('_')
            && name.starts_with(|one: char| one.is_ascii_uppercase())
            && name
                .bytes()
                .all(|one| one.is_ascii_uppercase() || one.is_ascii_digit() || one == b'_')
            && !said.is_empty()
            && !said.starts_with('=')
            // A drawn one is hidden whatever name it was given.
            && !mixes(said).all()
            && !many_digits(said)
    })
}

// Small letters and nothing else.
fn one_word(value: &str) -> bool {
    value.chars().all(char::is_lowercase)
}

/// The password of an address stands where nothing else can, so only a gap for one is let through.
pub(super) fn opens_a_link(word: &str) -> bool {
    word.chars().any(|one| one != HIDDEN)
        && !stands_for_another(word)
        && !is_a_common_word(word)
        && !word.starts_with('[')
        && (word.len() >= 4 || !word.chars().all(|one| one.is_ascii_digit()))
}

// Upper in the middle of lower, or words no dictionary joins: not a word somebody reads.
fn blended(value: &str) -> bool {
    let said = mixes(value);
    said.upper
        && said.lower
        && !value.contains(['-', '_', '.', ':', '/'])
        && value.chars().skip(1).any(char::is_uppercase)
}

/// Long enough, and mixed enough in one piece, to be drawn at random.
pub(super) fn dense(value: &str) -> bool {
    let value = &value[..value.floor_char_boundary(JUDGED)];
    let path = value.contains('/') && value.contains('.') || value.contains(['(', '{', '<', ',']);
    let hex = |one: &str| one.bytes().all(|one| one.is_ascii_hexdigit());
    !path
        && value
            .split(['-', '_', '.', ':'])
            .any(|one| match mixes(one).all() {
                true => one.len() >= 16 && !a_camel(one),
                false => one.len() >= 32 && (hex(one) || mixes(one).digit && many_digits(one)),
            })
}

fn many_digits(value: &str) -> bool {
    value.bytes().filter(u8::is_ascii_digit).count() * 8 >= value.len()
}

// getUserById2AndThenSome: one digit in a name of many words.
fn a_camel(value: &str) -> bool {
    let digits = value.bytes().filter(u8::is_ascii_digit).count();
    let turns = value
        .as_bytes()
        .windows(2)
        .filter(|two| two[0].is_ascii_lowercase() != two[1].is_ascii_lowercase())
        .count();
    digits <= 2 && turns * 3 <= value.len()
}

const OF_A_SENTENCE: &[&str] = &[
    "the", "your", "you", "must", "is", "are", "be", "to", "for", "with", "and", "or", "not",
    "please", "enter", "at", "in", "of", "su", "tu", "la", "el", "los", "las", "de", "del", "una",
    "un", "para", "con", "votre", "le", "les",
];

fn a_sentence(value: &str) -> bool {
    value
        .split_whitespace()
        .any(|one| OF_A_SENTENCE.contains(&one))
        || value.bytes().filter(u8::is_ascii_digit).count() < 3
}

// Words with a space between them are a sentence, unless one of them reads as none or they join as no sentence does.
fn a_phrase(value: &str) -> bool {
    if value.len() > JUDGED {
        return false;
    }
    let drawn = value.split_whitespace().any(|one| {
        let said = mixes(one);
        one.len() >= 5 && said.digit && said.letter() && !one.ends_with([',', '.', ')'])
    });
    let all: Vec<&str> = value.split(' ').collect();
    let joined = all.len() >= 4
        && all.iter().all(|one| one.len() >= 2 && one_word(one))
        && !all
            .iter()
            .any(|one| OF_A_SENTENCE.contains(one) || names_a_thing(one));
    drawn || joined
}

const COMMON: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "pass",
    "pwd",
    "secret",
    "token",
    "apikey",
    "api_key",
    "clave",
    "contraseña",
    "username",
    "user",
    "none",
    "null",
    "nil",
    "undefined",
    "true",
    "false",
    "required",
    "optional",
    "string",
    "str",
    "number",
    "integer",
    "boolean",
    "bool",
    "object",
    "any",
    "unknown",
    "text",
    "input",
    "field",
    "hidden",
    "example",
    "changeme",
    "change_me",
    "change-me",
    "placeholder",
    "redacted",
    "removed",
    "masked",
    "default",
    "empty",
    "prompt",
    "basic",
    "bearer",
    "digest",
    "plaintext",
    "plain",
    "disabled",
    "enabled",
    "auto",
    "base64",
    "sha1",
    "sha256",
    "sha512",
    "md5",
    "utf8",
    "utf-8",
    "pbkdf2",
    "argon2",
    "argon2id",
    "bcrypt",
    "scrypt",
    "x509",
    "oauth2",
    "ed25519",
    "rsa2048",
    "aes256",
    "u8",
    "i32",
    "u64",
];

fn is_a_common_word(value: &str) -> bool {
    if value.len() > LONGEST_WORD {
        return false;
    }
    let value = value.trim_matches(|one: char| !one.is_alphanumeric());
    value.is_empty() || COMMON.contains(&value.to_lowercase().as_str())
}

const OF_A_THING: &[&str] = &[
    "pass", "secret", "token", "key", "cred", "auth", "string", "field", "type", "text", "input",
    "value", "clave", "contrase", "user", "config",
];

// userPassword2 and SecretString are named after what they hold.
fn names_a_thing(value: &str) -> bool {
    if value.len() > LONGEST_WORD || !value.chars().all(|one| one.is_alphanumeric() || one == '_') {
        return false;
    }
    // userPassword2 may be one of two; Password2024 was chosen.
    if value.bytes().filter(u8::is_ascii_digit).count() >= 2 {
        return false;
    }
    let quiet = value.to_lowercase();
    OF_A_THING.iter().any(|one| quiet.contains(one))
}

// args.password, u8::from(2), &self.key[..4]: what a program works out, not what somebody chose.
fn is_code(value: &str) -> bool {
    let near = &value[..value.floor_char_boundary(JUDGED)];
    let opens = |one: &str| one.starts_with(|one: char| one.is_ascii_alphabetic() || one == '_');
    let word = |one: char| one.is_alphanumeric() || one == '_';
    let bare = near.trim_start_matches(['&', '*', '!']);
    let called = bare.split_once('(').is_some_and(|(call, given)| {
        let of_a_call = |one: char| word(one) || matches!(one, '.' | ':' | '!' | '<' | '>');
        let of_a_given =
            |one: char| of_a_call(one) || matches!(one, '&' | '*' | '(' | ',' | '"' | '\'');
        let named = given.is_empty() || given.contains(')') || given.chars().all(of_a_given);
        opens(call) && call.chars().all(of_a_call) && named
    });
    let mut parts = bare.split(['.', ':']).filter(|one| !one.is_empty());
    let numbered = bare.bytes().filter(u8::is_ascii_digit).count();
    let dotted = bare.contains(['.', ':'])
        && !mixes(bare).all()
        && parts.all(|one| opens(one) && one.chars().all(word))
        && (numbered == 0 || names_a_thing_in(bare) || bare.contains("::"));
    let typed = bare.split_once('<').is_some_and(|(name, kind)| {
        opens(name)
            && name.chars().all(word)
            && (kind.starts_with('[')
                || kind
                    .chars()
                    .all(|one| word(one) || matches!(one, '<' | '>' | ',' | '&' | ':'))
                    && !mixes(name).digit)
    });
    let picked = opens(bare) && bare.contains('[') && near.ends_with(']');
    let lent = bare.len() < near.len() && opens(bare) && bare.chars().all(word);
    lent || called || dotted || typed || picked || a_version(bare)
}

fn names_a_thing_in(value: &str) -> bool {
    value.split(['.', ':']).any(names_a_thing)
}

fn a_version(value: &str) -> bool {
    let mut rest = value;
    for _ in 0..2 {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let after = rest[digits..].strip_prefix('.');
        let (1..=4, Some(after)) = (digits, after) else {
            return false;
        };
        rest = after;
    }
    rest.starts_with(|one: char| one.is_ascii_digit())
}

// A gap somebody has to fill, the name of a variable or where a file is.
fn stands_for_another(value: &str) -> bool {
    let near = &value[..value.floor_char_boundary(JUDGED)];
    let bare = near.trim_matches(HIDDEN);
    let Some(first) = bare.chars().next() else {
        return true;
    };
    let one_letter = bare.chars().all(|one| one == first);
    let quiet = bare.to_lowercase();
    let digit = mixes(bare).digit;
    // Opened and closed: a drawn one can hold any two signs together.
    let opened = [
        ("{{", "}}"),
        ("${", "}"),
        ("$(", ")"),
        ("#{", "}"),
        ("<%", "%>"),
        ("%(", ")s"),
    ]
    .iter()
    .any(|(from, to)| {
        bare.split_once(from)
            .is_some_and(|(_, rest)| rest.contains(to))
    });
    let cut = [("...", ""), ("…", "")]
        .iter()
        .any(|(one, _)| bare.starts_with(one) || bare.ends_with(one));
    let filled = opened
        || cut
        || ["{{", "$(", "${"].iter().any(|one| bare.starts_with(one))
        || ["xxxx", "****", "•••"].iter().any(|one| bare.contains(one));
    let gap = (first == '<' && (bare.ends_with('>') || !digit))
        || (first == '{' && bare.ends_with('}') && !digit)
        || (first == '[' && bare.ends_with(']') && !digit)
        || (first == '%' && bare.len() > 2 && bare.ends_with('%'));
    let said = !digit
        && [
            "your-",
            "your_",
            "my-",
            "my_",
            "example",
            "changeme",
            "placeholder",
            "insert",
        ]
        .iter()
        .any(|one| quiet.starts_with(one));
    one_letter
        || filled
        || gap
        || said
        || is_a_common_word(bare)
        || a_variable(bare)
        || a_path(bare)
}

fn a_variable(value: &str) -> bool {
    let Some(name) = value.strip_prefix('$') else {
        return false;
    };
    let name = name.strip_prefix("env:").unwrap_or(name);
    let said = mixes(name);
    !name.is_empty()
        && name.chars().all(|one| {
            one.is_alphanumeric() || matches!(one, '_' | '-' | '>' | '.' | '[' | ']' | '\'')
        })
        && !(said.all() || (said.digit && !name.contains('_') && name.len() >= 8))
}

fn a_path(value: &str) -> bool {
    let drive = value.as_bytes();
    let rooted = value.starts_with("./")
        || value.starts_with("../")
        || value.starts_with("~/")
        || value.starts_with("\\\\")
        || (drive.len() > 2
            && drive[0].is_ascii_alphabetic()
            && drive[1] == b':'
            && matches!(drive[2], b'\\' | b'/'));
    // A key of an account may well start with one of these.
    rooted
        || (value.starts_with('/')
            && !(mixes(value).all()
                && !value.contains(['.', '-', '_'])
                && (value.len() >= 30 || !value[1..].contains('/'))))
}
