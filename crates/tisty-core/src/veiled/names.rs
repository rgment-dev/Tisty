//! What a name promises about the value beside it.

use std::borrow::Cow;

use super::value::Name;
use crate::agent::{sounds_like_a_credential, words_of};

const STEMS: &[&str] = &[
    "pass",
    "pwd",
    "pw",
    "psk",
    "secret",
    "token",
    "key",
    "cred",
    "clave",
    "contrase",
    "contrasena",
    "auth",
    "private",
    "bearer",
    "senha",
    "mnemonic",
    "salt",
    "seed",
    "id_rsa",
];
const PASSWORDS: &[&str] = &[
    "PASSWORD",
    "PASSWD",
    "PASSPHRASE",
    "PASSCODE",
    "PASSWORT",
    "CONTRASEÑA",
    "CONTRASENA",
    "CONTRASEA",
    "SENHA",
    "MNEMONIC",
    "SEEDPHRASE",
    "MOTDEPASSE",
    "REQUIREPASS",
    "STOREPASS",
    "KEYPASS",
];
// Only as a word of their own: they are also the start of others.
const SHORT_PASSWORDS: &[&str] = &["PASS", "PWD", "PW", "PSK", "CLAVE"];
const SECRETS: &[&str] = &[
    "SECRET",
    "APIKEY",
    "ACCESSTOKEN",
    "AUTHTOKEN",
    "REFRESHTOKEN",
    "BEARER",
    "ACCESSKEY",
    "PRIVATEKEY",
    "CREDENTIAL",
    "ACCOUNTKEY",
    "AUTHORIZATION",
    "SHAREDKEY",
    "ENCRYPTIONKEY",
    "SIGNINGKEY",
    "MASTERKEY",
    "SESSIONTOKEN",
    "IDTOKEN",
    "BOTTOKEN",
    "DEPLOYKEY",
    "AUTHKEY",
    "AUTHSALT",
    "LOGGEDINKEY",
    "LOGGEDINSALT",
    "NONCEKEY",
    "NONCESALT",
];
// What a name says about a secret without being one.
const ABOUT: &[&str] = &[
    "PATH",
    "FILE",
    "DIR",
    "NAME",
    "NAMES",
    "URL",
    "URI",
    "ID",
    "IDS",
    "LENGTH",
    "LEN",
    "SIZE",
    "COUNT",
    "MIN",
    "MAX",
    "TYPE",
    "FIELD",
    "HINT",
    "LABEL",
    "POLICY",
    "EXPIRES",
    "EXPIRY",
    "EXPIRATION",
    "TTL",
    "STDIN",
    "PROMPT",
    "PLACEHOLDER",
    "TITLE",
    "TEXT",
    "ERROR",
    "MESSAGE",
    "INPUT",
    "FORM",
    "RESET",
    "ENDPOINT",
    "ALGORITHM",
    "ALG",
    "FORMAT",
    "VERSION",
    "AGE",
    "RULES",
    "REQUIRED",
    "ENABLED",
    "METHOD",
    "MODE",
    "MANAGER",
    "STORE",
    "PROVIDER",
    "SERVICE",
    "HEADER",
    "PREFIX",
    "ENV",
    "VAR",
    "REF",
    "USAGE",
    "LIMIT",
    "AT",
    "ON",
    "DATE",
    "TIME",
    "TIMEOUT",
    "CHANGED",
    "UPDATED",
    "STRENGTH",
    "SCORE",
    "ATTEMPTS",
    "CHECK",
    "VISIBLE",
    "GIVEN",
    "BODY",
    "THRU",
    "BUTTON",
];

fn may_say_it(name: &str) -> bool {
    let bytes = name.as_bytes();
    (0..bytes.len()).any(|at| {
        STEMS.iter().any(|stem| {
            bytes
                .get(at..at + stem.len())
                .is_some_and(|said| said.eq_ignore_ascii_case(stem.as_bytes()))
        })
    })
}

// A signature proves something and an author signs it: neither opens anything, and logs are full of both.
fn said_in_the_open(loud: &str) -> bool {
    let author = loud.contains("AUTHOR") && !loud.contains("AUTHORI");
    (author || loud.ends_with("SIGNATURE") || loud.contains("PUBLIC"))
        && !loud.contains("TOKEN")
        && !loud.contains("SECRET")
        && !loud.contains("PASS")
}

/// What is left of a letter that was written in two, or that could not be read.
pub(super) fn is_lost(one: char) -> bool {
    matches!(one, '\u{300}'..='\u{36f}' | '\u{fffd}')
}

pub(super) fn of(name: &str, before: &str) -> Option<Name> {
    let whole: Cow<'_, str> = match name.contains(is_lost) {
        true => name.replace(is_lost, "").into(),
        false => name.into(),
    };
    let alone = whole.trim_matches(['-', '.', '_']);
    if alone.is_empty() || !may_say_it(alone) {
        return None;
    }
    let mut words = words_of(alone);
    if words.len() == 1 && matches!(words[0].as_str(), "KEY" | "TOKEN" | "PHRASE" | "CODE") {
        words.insert(0, before.to_uppercase());
    }
    let flat = words.concat();
    if said_in_the_open(&flat) {
        return None;
    }
    let sounds = sounds_like_a_credential(alone);
    let numbered = |one: &&String| !one.bytes().all(|one| one.is_ascii_digit());
    let last = words.iter().rev().find(numbered).map_or("", String::as_str);
    if ABOUT.contains(&last) {
        return sounds.then_some(Name::Perhaps);
    }
    // DB_PASS_PROD holds one; passThru does not.
    let parted = alone.contains(['_', '-']);
    let short = |one: &str| SHORT_PASSWORDS.contains(&one);
    if PASSWORDS.iter().any(|one| flat.contains(one))
        || short(last)
        || last.ends_with("DBPASS")
        || (parted && words.iter().any(|one| short(one)))
    {
        return Some(Name::Password);
    }
    if SECRETS.iter().any(|one| flat.contains(one)) || (last == "TOKEN" && words.len() > 1) {
        return Some(Name::Secret);
    }
    sounds.then_some(Name::Perhaps)
}
