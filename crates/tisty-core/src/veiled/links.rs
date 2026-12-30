//! What gives a key away by itself: a provider's prefix, the password of an address, a parameter that holds one.

use std::ops::Range;

use super::view::View;
use super::{Hidden, value};
use crate::agent::{
    KNOWN_STARTS, SHORTEST_ALONE, SHORTEST_KNOWN, a_key_named, holds_a_secret, links_in,
};

const LONGEST_HOST: usize = 1024;
const LONGEST_SCHEME: usize = 32;
const LONGEST_LINK: usize = 8 * 1024;
const JUDGED: usize = 512;

pub(super) fn find(view: &View, found: &mut Vec<Hidden>) {
    let mut hide = |at: Range<usize>, named: &str| found.push(Hidden::new(view.span(at), named));
    passwords(&view.text, &mut hide);
    links(&view.text, &mut hide);
    keys(&view.text, &mut hide);
    hashes(&view.text, &mut hide);
}

fn passwords(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    for (at, mark) in text.match_indices("://") {
        let long = text[..at]
            .bytes()
            .rev()
            .take(LONGEST_SCHEME)
            .take_while(|one| one.is_ascii_alphanumeric() || matches!(one, b'+' | b'.' | b'-'))
            .count();
        let scheme = &text[at - long..at];
        let from = at + mark.len();
        let rest = &text[from..text.floor_char_boundary(from + LONGEST_HOST)];
        let ends =
            |one: char| one.is_whitespace() || matches!(one, '"' | '<' | '>' | '|' | '\u{2}');
        let link = address(&rest[..rest.find(ends).unwrap_or(rest.len())]);
        let host = &link[..link.find(['/', '?', '#']).unwrap_or(link.len())];
        // Before the first slash there is a port, unless what is there is a password that holds one.
        let port = host
            .rsplit_once(':')
            .is_none_or(|(_, port)| port.bytes().all(|one| one.is_ascii_digit()));
        let Some((who, _)) = host
            .rsplit_once('@')
            .or_else(|| link.split_once('@').filter(|_| !port))
        else {
            continue;
        };
        match who.split_once(':') {
            Some((name, word)) if value::opens_a_link(word) => {
                hide(from + name.len() + 1..from + who.len(), scheme);
            }
            None if who.len() >= SHORTEST_KNOWN && value::dense(who) => {
                hide(from..from + who.len(), scheme);
            }
            _ => {}
        }
    }
}

// A quote closes an address, unless it stands inside its password.
fn address(said: &str) -> &str {
    let Some(quote) = said.find(['\'', '`']) else {
        return said;
    };
    let near = &said[..quote];
    let inside = !near.contains('@')
        && said.rfind('@').is_some_and(|at| {
            let mut quotes = said[..at].match_indices(['\'', '`']);
            quotes.all(|(quote, _)| {
                said[..quote].ends_with(char::is_alphanumeric)
                    && said[quote + 1..].starts_with(char::is_alphanumeric)
            })
        });
    if inside { said } else { near }
}

// An address that is a key itself: whoever has it can write there.
const KEYS_THEMSELVES: &[&str] = &[
    "://discordapp.com/api/webhooks/",
    "://api.telegram.org/bot",
    ".webhook.office.com/webhookb2/",
    ".logic.azure.com",
    "://hooks.zapier.com/hooks/catch/",
];

fn links(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    for (from, to) in links_in(text) {
        let link = &text[from..to.min(text.floor_char_boundary(from + LONGEST_LINK))];
        let hook = KNOWN_STARTS
            .iter()
            .find(|one| one.contains("://") && link.starts_with(**one));
        let head = &link[..link.floor_char_boundary(128)];
        if KEYS_THEMSELVES.iter().any(|one| head.contains(one)) {
            hide(from..to, "https");
            continue;
        }
        if let Some(hook) = hook.filter(|one| link.len() >= SHORTEST_KNOWN.max(one.len() + 1)) {
            hide(from..to, hook);
            continue;
        }
        for param in crate::record_link::secret_params(link) {
            if let Some((name, word)) = param.split_once('=')
                && holds_a_secret(param)
            {
                let at = word.as_ptr() as usize - text.as_ptr() as usize;
                hide(at..at + word.len(), name);
            }
        }
    }
}

fn of_a_word(one: u8) -> bool {
    one.is_ascii_alphanumeric() || matches!(one, b'_' | b'-' | b'.')
}

// The signs of base64, which some have in the middle and where others would have ended.
fn of_its_tail(one: u8) -> bool {
    of_a_word(one) || matches!(one, b'+' | b'/' | b'=')
}

const WITH_ANY_SIGN: &[&str] = &["sntrys_", "whsec_"];

fn with_signs(word: &str) -> Option<&'static str> {
    let named = WITH_ANY_SIGN.iter().find(|one| word.starts_with(**one))?;
    let said = value::mixes(word);
    (word.len() >= SHORTEST_KNOWN && said.digit && said.upper).then_some(*named)
}

fn keys(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    let bytes = text.as_bytes();
    // Where what those signs join ends, the same for each word in it.
    let (mut at, mut joined) = (0, 0);
    while at < bytes.len() {
        if !of_a_word(bytes[at]) {
            at += 1;
            continue;
        }
        let long = bytes[at..]
            .iter()
            .take_while(|one| of_a_word(**one))
            .count();
        let whole = &text[at..at + long];
        let word = whole.trim_end_matches(['.', '-']);
        if at >= joined {
            let run = bytes[at..].iter().take_while(|one| of_its_tail(**one));
            joined = at + run.count();
        }
        let tail = joined - at - long;
        for start in 0..word.len() {
            let left = word.len() - start;
            if left + tail < SHORTEST_KNOWN {
                break;
            }
            let bounded = start == 0 || !word.as_bytes()[start - 1].is_ascii_alphanumeric();
            if !bounded {
                continue;
            }
            let said = &word[start..start + left.min(JUDGED)];
            let signed = &text[at + start..text.floor_char_boundary(at + start + JUDGED)];
            let signed = &signed[..signed.len().min(long - start + tail)];
            let named = a_key_named(said)
                .filter(|one| left >= SHORTEST_KNOWN && is_a_key(one, said))
                .or_else(|| another_key(said).filter(|_| left >= SHORTEST_KNOWN))
                .or_else(|| with_signs(signed));
            if let Some(named) = named {
                // What follows with no space may still be of it.
                let ends = match tail {
                    0 => at + word.len(),
                    _ => at + long + tail,
                };
                hide(at + start..ends, named);
                at += tail;
                break;
            }
        }
        at += long;
    }
}

// These also open names a person gives: sk-learn-something-v2.
fn is_a_key(named: &str, word: &str) -> bool {
    let rest = &word[named.len()..];
    !matches!(named, "sk-" | "SG." | "hf_" | "npm_")
        || value::mixes(rest).all()
        || rest
            .split(['-', '_', '.'])
            .any(|one| one.len() >= SHORTEST_ALONE)
}

const MORE_STARTS: &[&str] = &[
    "GOCSPX-",
    "gsk_",
    "xai-",
    "r8_",
    "pplx-",
    "whsec_",
    "dckr_pat_",
    "hvs.",
    "pypi-",
    "ATATT3x",
    "glrt-",
    "glptt-",
    "glsoat-",
    "rk_test_",
    "xoxc-",
    "xoxd-",
    "xoxs-",
    "shpca_",
    "shppa_",
    "glsa_",
    "ntn_",
    "secret_",
    "sntrys_",
    "nvapi-",
    "tskey-",
    "PMAK-",
    "dapi",
    "sbp_",
    "sb_secret_",
    "AGE-SECRET-KEY-1",
    "ABIA",
    "ACCA",
    "EAAC",
    "NRAK-",
    "figd_",
    "sq0",
    "rubygems_",
    "LTAI",
    "bearer_",
];
// A whole private key, written in base64 as a cluster keeps it.
pub(super) const WRAPPED_KEYS: &[&str] = &[
    "LS0tLS1CRUdJTiBQUklW",
    "LS0tLS1CRUdJTiBSU0Eg",
    "LS0tLS1CRUdJTiBPUEVO",
    "LS0tLS1CRUdJTiBFQyBQ",
    "LS0tLS1CRUdJTiBFTkNS",
    "LS0tLS1CRUdJTiBEU0Eg",
    "LS0tLS1CRUdJTiBQR1AgUFJJ",
];

fn another_key(word: &str) -> Option<&'static str> {
    if let Some(named) = WRAPPED_KEYS.iter().find(|one| word.starts_with(**one)) {
        return Some(named);
    }
    let named = MORE_STARTS.iter().find(|one| word.starts_with(**one))?;
    let rest = &word[named.len()..];
    let said = value::mixes(rest);
    let longest = rest.split(['-', '_', '.']).map(str::len).max().unwrap_or(0);
    (said.digit && (said.lower || said.upper) && longest >= 12).then_some(*named)
}

const HASHES: &[&str] = &[
    "$2a$", "$2b$", "$2y$", "$apr1$", "$1$", "$5$", "$6$", "$y$", "$argon2",
];

// What a system keeps of a password, which can be tried until it gives it.
fn hashes(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    for (at, _) in text.match_indices('$') {
        let rest = &text[at..text.floor_char_boundary(at + JUDGED)];
        if HASHES.iter().any(|one| rest.starts_with(one)) {
            let of = |one: char| {
                one.is_ascii_alphanumeric()
                    || matches!(one, '$' | '.' | '/' | '+' | '=' | ',' | '-')
            };
            let long = rest.find(|one| !of(one)).unwrap_or(rest.len());
            if long >= SHORTEST_ALONE {
                hide(at..at + long, "hash");
            }
        }
    }
}
