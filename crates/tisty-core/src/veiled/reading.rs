//! Whether a file has words at all, and whether another way to read it shows a secret that one does not.

use std::borrow::Cow;

use super::{Hides, Seal, Stopped, told_while, veiled_while, words};

/// One letter in so many that is none, and it is no text.
const FEW: usize = 100;

fn says_wide(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff])
}

/// The words of a file, whichever way they were written. None when it is no text.
pub fn text_of(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let text = words(bytes);
    let (mut all, mut none) = (0, 0);
    for one in text.chars() {
        all += 1;
        let quiet = one.is_control() && !"\t\n\r\x0c\x1b".contains(one);
        none += usize::from(quiet || one == char::REPLACEMENT_CHARACTER);
    }
    (none * FEW <= all).then_some(text)
}

/// Whether what is about to be given still says a secret when it is read another way: a file may hold a part written
/// with one byte for a letter and another with two, and what reads as nothing here is put together by whoever gets it.
/// None once nobody waits for it.
pub fn says_more(bytes: &[u8], covered: Option<&str>, stopped: Stopped<'_>) -> Option<bool> {
    let says = |bytes: &mut dyn Iterator<Item = u8>| {
        let bare: Vec<u8> = bytes.filter(|one| *one != 0).collect();
        let seal = Seal::new([0; 32], "");
        let text = String::from_utf8_lossy(&bare);
        veiled_while(&text, Hides::Known, &seal, stopped).map(|one| !one.found.is_empty())
    };
    Some(match covered {
        None => !told_while(bytes, stopped)?.found.is_empty() || says(&mut bytes.iter().copied())?,
        Some(_) if !bytes.contains(&0) && !says_wide(bytes) => false,
        Some(text) => {
            says(&mut text.bytes())?
                || says(&mut text.encode_utf16().flat_map(u16::to_le_bytes))?
                || says(&mut text.encode_utf16().flat_map(u16::to_be_bytes))?
        }
    })
}
