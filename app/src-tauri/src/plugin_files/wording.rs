//! The words of a file, whichever way they were written, and whether another way to read it shows a secret that one
//! does not.

use std::borrow::Cow;

use tisty_core::api::documents::arriving;
use tisty_core::api::sharing::shaped::Seals;
use tisty_core::api::sharing::veiled::{
    Hides, Seal, Stopped, Veiled, told_while, veiled_while, words,
};
use tisty_plugin::calls::Refused;

/// One letter in so many that is none, and it is no text.
const FEW: usize = 100;
/// Its tags are opened one inside another, which takes many times its size.
const PAGE_AT_MOST: usize = 8 * 1024 * 1024;

fn says_wide(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff])
}

/// None when it is no text.
pub fn read(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let text = words(bytes);
    let (mut all, mut none) = (0, 0);
    for one in text.chars() {
        all += 1;
        let quiet = one.is_control() && !"\t\n\r\x0c\x1b".contains(one);
        none += usize::from(quiet || one == char::REPLACEMENT_CHARACTER);
    }
    (none * FEW <= all).then_some(text)
}

pub fn covered(
    text: &str,
    hides: Hides,
    seal: &Seal,
    stopped: Stopped<'_>,
) -> Result<Veiled, Refused> {
    veiled_while(text, hides, seal, stopped).ok_or(Refused::Cancelled)
}

/// Its words as Markdown. What is hidden in the page goes hidden into it, and it is looked at again: a tag in the
/// middle of a word cuts it for whoever reads the page as it is written.
pub fn markdown(
    name: &str,
    bytes: &[u8],
    shown: Option<Veiled>,
    seals: Seals<'_>,
    stopped: Stopped<'_>,
) -> Result<Veiled, Refused> {
    let ending = name.rsplit_once('.').map(|(_, one)| one);
    let page = match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "docx" => {
            let page = arriving::words_of_word(bytes).ok_or(Refused::Unfit)?;
            covered(&page, Hides::Known, &seals(0), stopped)?
        }
        "html" | "htm" => shown.ok_or(Refused::Unfit)?,
        _ => return shown.ok_or(Refused::Unfit),
    };
    if page.text.len() > PAGE_AT_MOST {
        return Err(Refused::TooBig);
    }
    let said = arriving::from_html_that_fits(&page.text).ok_or(Refused::TooBig)?;
    let mut again = covered(&said, Hides::Known, &seals(1), stopped)?;
    again.found.extend(page.found);
    Ok(again)
}

/// Whether what is about to be given still says a secret when it is read another way: a file may hold a part written
/// with one byte for a letter and another with two, and what reads as nothing here is put together by whoever gets it.
pub fn says_more(bytes: &[u8], shown: Option<&str>, stopped: Stopped<'_>) -> Result<bool, Refused> {
    let says = |bytes: &mut dyn Iterator<Item = u8>| {
        let bare: Vec<u8> = bytes.filter(|one| *one != 0).collect();
        let seal = Seal::new([0; 32], "");
        let text = String::from_utf8_lossy(&bare);
        covered(&text, Hides::Known, &seal, stopped).map(|one| !one.found.is_empty())
    };
    Ok(match shown {
        None => {
            let told = told_while(bytes, stopped).ok_or(Refused::Cancelled)?;
            !told.found.is_empty() || says(&mut bytes.iter().copied())?
        }
        Some(_) if !bytes.contains(&0) && !says_wide(bytes) => false,
        Some(text) => {
            says(&mut text.bytes())?
                || says(&mut text.encode_utf16().flat_map(u16::to_le_bytes))?
                || says(&mut text.encode_utf16().flat_map(u16::to_be_bytes))?
        }
    })
}
