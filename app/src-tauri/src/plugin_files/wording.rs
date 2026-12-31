//! The words of a file as Markdown.

use tisty_core::api::documents::arriving;
use tisty_core::api::sharing::shaped::Seals;
use tisty_core::api::sharing::veiled::{Hides, Seal, Stopped, Veiled, veiled_while};
use tisty_plugin::calls::Refused;

/// Its tags are opened one inside another, which takes many times its size.
const PAGE_AT_MOST: usize = 8 * 1024 * 1024;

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
