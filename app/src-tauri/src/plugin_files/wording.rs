//! The words of a file, whichever way they were written, and whether another way to read it shows a secret that one
//! does not.

use std::borrow::Cow;

use tisty_core::api::sharing::veiled::{Hides, Seal, told, veiled, words};

/// One letter in so many that is none, and it is no text.
const FEW: usize = 100;

// What Windows writes from 0x80 to 0x9f where the first 256 letters of Unicode have none.
const OF_WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn says_wide(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff])
}

/// None when it is no text.
pub fn read(bytes: &[u8]) -> Option<Cow<'_, str>> {
    if !says_wide(bytes) && !bytes.contains(&0) && !mostly_utf8(bytes) {
        let quiet = |one: &u8| *one < 0x20 && !b"\t\n\r\x0c\x1b".contains(one);
        let none = bytes.iter().filter(|one| quiet(one)).count();
        let letter = |one: &u8| match one {
            0x80..=0x9f => OF_WINDOWS[usize::from(one - 0x80)],
            _ => char::from(*one),
        };
        return (none * FEW <= bytes.len()).then(|| bytes.iter().map(letter).collect());
    }
    let text = words(bytes);
    let (mut all, mut none) = (0, 0);
    for one in text.chars() {
        all += 1;
        none += usize::from(matches!(one, '\0' | char::REPLACEMENT_CHARACTER));
    }
    (none * FEW <= all).then_some(text)
}

// A log cut in the middle of a letter is still what the rest of it is.
fn mostly_utf8(bytes: &[u8]) -> bool {
    if std::str::from_utf8(bytes).is_ok() {
        return true;
    }
    let (mut read, mut broken) = (0, 0);
    for one in String::from_utf8_lossy(bytes).chars() {
        match one {
            char::REPLACEMENT_CHARACTER => broken += 1,
            _ => read += usize::from(!one.is_ascii()),
        }
    }
    read > broken
}

/// Whether what is about to be given still says a secret when it is read another way: a file may hold a part written
/// with one byte for a letter and another with two, and what reads as nothing here is put together by whoever gets it.
pub fn says_more(bytes: &[u8], covered: Option<&str>) -> bool {
    let says = |bytes: &mut dyn Iterator<Item = u8>| {
        let bare: Vec<u8> = bytes.filter(|one| *one != 0).collect();
        let seal = Seal::new([0; 32], "");
        let text = String::from_utf8_lossy(&bare);
        !veiled(&text, Hides::Known, &seal).found.is_empty()
    };
    match covered {
        None => !told(bytes).is_empty() || says(&mut bytes.iter().copied()),
        Some(_) if !bytes.contains(&0) && !says_wide(bytes) => false,
        Some(text) => {
            says(&mut text.bytes())
                || says(&mut text.encode_utf16().flat_map(u16::to_le_bytes))
                || says(&mut text.encode_utf16().flat_map(u16::to_be_bytes))
        }
    }
}
